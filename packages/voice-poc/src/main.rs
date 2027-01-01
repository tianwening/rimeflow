use anyhow::{bail, Context, Result};
use hound::WavReader;
use std::env;
use std::path::{Path, PathBuf};
use voice_protocol::client::{reset_helper, with_helper};
use voice_protocol::{f32s_to_le_bytes, Request, Response};

const SAMPLE_RATE: i32 = 16_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Full,
    Cancel,
}

struct Args {
    helper: PathBuf,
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
                        "usage: rimeflow-voice-poc <helper> <input.wav> <model-dir> \
                         [--cancel] [--chunk-ms <ms>] [--hotwords <text>]"
                    );
                    std::process::exit(0);
                }
                value if value.starts_with('-') => bail!("unknown option: {value}"),
                value => positional.push(PathBuf::from(value)),
            }
        }
        if positional.len() != 3 {
            bail!("expected <helper>, <input.wav>, and <model-dir>");
        }
        if chunk_ms == 0 {
            bail!("--chunk-ms must be greater than zero");
        }
        let helper = positional.remove(0);
        let wav = positional.remove(0);
        let model_dir = positional.remove(0);
        if !helper.is_file() {
            bail!("helper is not a file: {}", helper.display());
        }
        if !model_dir.is_dir() {
            bail!("model directory does not exist: {}", model_dir.display());
        }
        Ok(Self {
            helper,
            wav,
            model_dir,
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

fn send_ok(
    helper: &mut voice_protocol::client::HelperProcess,
    request: Request,
    payload: &[u8],
) -> Result<()> {
    match helper.send(request, payload)? {
        Response::Ok => Ok(()),
        Response::Error { message, .. } => bail!("{message}"),
        other => bail!("unexpected response: {other:?}"),
    }
}

fn run(args: &Args) -> Result<()> {
    let samples = load_wav(&args.wav)?;
    let duration_ms = samples.len() as f32 * 1000.0 / SAMPLE_RATE as f32;
    println!(
        "wav={} samples={} duration_ms={duration_ms:.0}",
        args.wav.display(),
        samples.len()
    );

    let model_dir = args.model_dir.to_string_lossy().into_owned();
    let chunk_len = ((SAMPLE_RATE as u64 * args.chunk_ms as u64) / 1000).max(1) as usize;
    let cancel_after = samples.len() / 2;

    with_helper(&args.helper, |helper| {
        send_ok(
            helper,
            Request::AsrPrewarm {
                model_dir: model_dir.clone(),
            },
            &[],
        )?;
        let session_id = match helper.send(
            Request::AsrOnlineOpen {
                model_dir: model_dir.clone(),
                hotwords: args.hotwords.clone(),
            },
            &[],
        )? {
            Response::Session { session_id } => session_id,
            Response::Error { message, .. } => bail!("open failed: {message}"),
            other => bail!("unexpected open response: {other:?}"),
        };

        let mut fed = 0usize;
        let mut last_partial = String::new();
        let mut partial_updates = 0usize;
        for chunk in samples.chunks(chunk_len) {
            if args.mode == Mode::Cancel && fed >= cancel_after {
                send_ok(helper, Request::AsrOnlineClose { session_id }, &[])?;
                let payload = f32s_to_le_bytes(&[0.0; 160]);
                let rejected = matches!(
                    helper.send(
                        Request::AsrOnlineFeed {
                            session_id,
                            sample_rate: SAMPLE_RATE,
                            return_text: true,
                        },
                        &payload,
                    )?,
                    Response::Error { .. }
                );
                if !rejected {
                    bail!("closed session still accepted audio");
                }
                println!(
                    "cancelled after_ms={} session={session_id} closed_input_rejected={rejected}",
                    fed as f32 * 1000.0 / SAMPLE_RATE as f32
                );
                return Ok(());
            }
            let payload = f32s_to_le_bytes(chunk);
            let text = match helper.send(
                Request::AsrOnlineFeed {
                    session_id,
                    sample_rate: SAMPLE_RATE,
                    return_text: true,
                },
                &payload,
            )? {
                Response::Text { text } => text,
                Response::Error { message, .. } => bail!("feed failed: {message}"),
                other => bail!("unexpected feed response: {other:?}"),
            };
            fed += chunk.len();
            if text != last_partial {
                println!(
                    "partial[{}ms] {text}",
                    fed as f32 * 1000.0 / SAMPLE_RATE as f32
                );
                last_partial = text;
                partial_updates += 1;
            }
        }

        let stream_final = match helper.send(
            Request::AsrOnlineFinish {
                session_id,
                sample_rate: SAMPLE_RATE,
                silence_samples: 0,
            },
            &[],
        )? {
            Response::Text { text } => text,
            Response::Error { message, .. } => bail!("finish failed: {message}"),
            other => bail!("unexpected finish response: {other:?}"),
        };
        println!("stream_final {stream_final}");

        let mut refined = vec![0.0f32; (SAMPLE_RATE as usize) / 5];
        refined.extend_from_slice(&samples);
        refined.resize(refined.len() + SAMPLE_RATE as usize * 4 / 5, 0.0);
        let final_text = match helper.send(
            Request::AsrOfflineDecode {
                model_dir: model_dir.clone(),
                hotwords: args.hotwords.clone(),
                sample_rate: SAMPLE_RATE,
            },
            &f32s_to_le_bytes(&refined),
        )? {
            Response::Text { text } => text,
            Response::Error { message, .. } => bail!("offline decode failed: {message}"),
            other => bail!("unexpected offline decode response: {other:?}"),
        };
        println!("final {final_text}");
        println!(
            "done mode={:?} partial_updates={partial_updates}",
            args.mode
        );
        Ok(())
    })?;
    reset_helper();
    Ok(())
}

fn main() -> Result<()> {
    run(&Args::parse()?)
}
