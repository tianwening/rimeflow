use anyhow::{bail, Context, Result};
use hound::WavReader;
use std::env;
use std::path::{Path, PathBuf};
use voice_offline::VoiceCore;

const SAMPLE_RATE: i32 = 16_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Full,
    Cancel,
}

struct Args {
    wav: PathBuf,
    model_dir: PathBuf,
    mode: Mode,
    chunk_ms: u32,
    hotwords: String,
}

impl Args {
    fn parse() -> Result<Self> {
        let mut positional = Vec::new();
        let mut mode = Mode::Full;
        let mut chunk_ms = 250;
        let mut hotwords = String::new();
        let mut args = env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--cancel" => mode = Mode::Cancel,
                "--chunk-ms" => {
                    chunk_ms = args
                        .next()
                        .context("--chunk-ms requires a value")?
                        .parse()
                        .context("--chunk-ms must be a positive integer")?;
                }
                "--hotwords" => {
                    hotwords = args.next().context("--hotwords requires a value")?;
                }
                "-h" | "--help" => {
                    println!(
                        "usage: rimeflow-voice-poc <input.wav> <model-dir> \
                         [--cancel] [--chunk-ms <ms>] [--hotwords <text>]"
                    );
                    std::process::exit(0);
                }
                value if value.starts_with('-') => bail!("unknown option: {value}"),
                value => positional.push(PathBuf::from(value)),
            }
        }
        if positional.len() != 2 {
            bail!("expected <input.wav> and <model-dir>");
        }
        if chunk_ms == 0 {
            bail!("--chunk-ms must be greater than zero");
        }
        Ok(Self {
            wav: positional.remove(0),
            model_dir: positional.remove(0),
            mode,
            chunk_ms,
            hotwords,
        })
    }
}

fn load_wav(path: &Path) -> Result<Vec<f32>> {
    let mut reader =
        WavReader::open(path).with_context(|| format!("failed to open WAV {}", path.display()))?;
    let spec = reader.spec();
    if spec.sample_rate != SAMPLE_RATE as u32 || spec.channels != 1 {
        bail!(
            "expected 16 kHz mono WAV, got {} Hz / {} channels",
            spec.sample_rate,
            spec.channels
        );
    }
    let samples: Vec<f32> = match (spec.sample_format, spec.bits_per_sample) {
        (hound::SampleFormat::Int, 16) => reader
            .samples::<i16>()
            .map(|sample| sample.map(|value| value as f32 / 32768.0))
            .collect::<std::result::Result<_, _>>()
            .context("failed to decode i16 WAV samples")?,
        (hound::SampleFormat::Float, 32) => reader
            .samples::<f32>()
            .collect::<std::result::Result<_, _>>()
            .context("failed to decode f32 WAV samples")?,
        (format, bits) => bail!("unsupported WAV format {format:?} / {bits} bits"),
    };
    if samples.is_empty() {
        bail!("WAV contains no samples");
    }
    Ok(samples)
}

fn run(args: &Args) -> Result<()> {
    let samples = load_wav(&args.wav)?;
    let duration_ms = samples.len() as f32 * 1000.0 / SAMPLE_RATE as f32;
    println!(
        "wav={} samples={} duration_ms={duration_ms:.0}",
        args.wav.display(),
        samples.len()
    );

    let mut core = VoiceCore::with_itn_dir(None);
    core.asr_prewarm(&args.model_dir)
        .with_context(|| format!("failed to prewarm {}", args.model_dir.display()))?;
    let session_id = core
        .asr_online_open(&args.model_dir, &args.hotwords)
        .context("failed to open streaming session")?;
    let chunk_len = ((SAMPLE_RATE as u64 * args.chunk_ms as u64) / 1000).max(1) as usize;
    let cancel_after = samples.len() / 2;
    let mut fed = 0usize;
    let mut last_partial = String::new();
    let mut partial_updates = 0usize;

    for chunk in samples.chunks(chunk_len) {
        if args.mode == Mode::Cancel && fed >= cancel_after {
            core.asr_online_close(session_id)
                .context("failed to cancel streaming session")?;
            let rejected = core
                .asr_online_feed(session_id, SAMPLE_RATE, &[0.0; 160], true)
                .is_err();
            if !rejected {
                bail!("closed session still accepted audio");
            }
            println!(
                "cancelled after_ms={} session={session_id} closed_input_rejected={rejected}",
                fed as f32 * 1000.0 / SAMPLE_RATE as f32
            );
            return Ok(());
        }
        let partial = core
            .asr_online_feed(session_id, SAMPLE_RATE, chunk, true)
            .context("failed to feed streaming session")?;
        fed += chunk.len();
        if let Some(text) = partial {
            if text != last_partial {
                println!(
                    "partial[{}ms] {text}",
                    fed as f32 * 1000.0 / SAMPLE_RATE as f32
                );
                last_partial = text;
                partial_updates += 1;
            }
        }
    }

    let stream_final = core
        .asr_online_finish(session_id, SAMPLE_RATE, 0)
        .context("failed to finish streaming session")?;
    println!("stream_final {stream_final}");

    let mut refined = vec![0.0f32; (SAMPLE_RATE as usize) / 5];
    refined.extend_from_slice(&samples);
    refined.resize(refined.len() + SAMPLE_RATE as usize * 4 / 5, 0.0);
    let final_text = core
        .asr_offline_decode(&args.model_dir, &args.hotwords, SAMPLE_RATE, &refined)
        .context("failed to decode offline final")?;
    println!("final {final_text}");
    println!(
        "done mode={:?} partial_updates={partial_updates}",
        args.mode
    );
    Ok(())
}

fn main() -> Result<()> {
    run(&Args::parse()?)
}
