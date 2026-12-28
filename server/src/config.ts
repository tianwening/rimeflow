export interface ServerConfig {
  host: string;
  port: number;
  dataDir: string;
}

const DEFAULT_HOST = "127.0.0.1";
const DEFAULT_PORT = 8787;
const DEFAULT_DATA_DIR = "./data";

function parsePort(value: string | undefined): number {
  if (value === undefined || value.trim() === "") {
    return DEFAULT_PORT;
  }

  const port = Number.parseInt(value, 10);
  if (!Number.isInteger(port) || port < 1 || port > 65535) {
    throw new Error(`Invalid RIMEFLOW_PORT: ${value}`);
  }
  return port;
}

export function loadConfig(
  env: NodeJS.ProcessEnv = process.env,
): ServerConfig {
  return {
    host: env.RIMEFLOW_HOST?.trim() || DEFAULT_HOST,
    port: parsePort(env.RIMEFLOW_PORT),
    dataDir: env.RIMEFLOW_DATA_DIR?.trim() || DEFAULT_DATA_DIR,
  };
}
