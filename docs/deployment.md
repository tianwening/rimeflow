# RimeFlow Server 自托管部署

## 1. 当前状态与边界

服务端已实现协议 v1 的中继能力：设备注册、配对邀请、成员证书、设备撤销、端到端加密信封、
SQLite 离线队列、ACK 游标、WebSocket 实时转发与定时清理。实现位于 `server/`，测试与构建
方式见 [testing.md](testing.md) 和 [sync-protocol.md](sync-protocol.md)。

RimeFlow **不运营官方公共中继**。跨网络同步使用用户自己部署的服务端，设备组之间互不共享
服务端；单个自建节点只承载用户自己的设备。服务端是盲中继和带 TTL 的密文离线邮箱：

- 看不到剪贴板明文、词库内容、私钥或配对秘密；
- 可以看到设备 ID、设备组、消息类型、时间、密文大小和路由元数据；
- 离线消息默认保存 7 天，到期清理；
- 服务端不是主数据源，清空队列不会删除设备本地历史，也不会影响离线输入。

同步默认关闭。只部署服务端或只完成配对都不会自动上传剪贴板；用户必须在客户端明确开启
“启用剪贴板同步”。自动写入系统剪贴板是另一个默认关闭的选项。

| 使用方式 | 当前状态 | 是否需要服务器 |
| --- | --- | --- |
| 单机/离线使用 | 已实现，默认模式 | 否 |
| 同一 Wi-Fi 下设备直连 | 核心、macOS/Windows 配对与直连已实现并完成跨机 C ABI 验证；完整 UI 验收待完成，见 [lan-direct-sync.md](lan-direct-sync.md) | 否 |
| 跨网络同步 | 已实现 | 需要用户自建 RimeFlow Server |
| 用户 VPS / 云服务器 | 已实现，适合有公网 IP 和域名的场景 | 是 |
| 用户 NAS / 家庭服务器 | 同一服务端，可用隧道/私有网络接入 | 是，不必是 VPS |
| 官方公共中继 | 不提供 | 不适用 |

面向普通用户的安装、配对和开关说明见 [sync-guide.md](sync-guide.md)；本文侧重服务器部署与运维。

## 2. 环境要求

### 2.1 公网域名模式（推荐 VPS）

- Linux 或 macOS 主机（NAS 通常通过 SSH 进入 Linux shell）；
- Docker Engine 与 Docker Compose v2（`docker compose version` 可用）；
- 一个解析到该主机公网 IP 的域名，例如 `sync.example.com`；
- 入站 TCP 80、TCP 443，建议同时放行 UDP 443（HTTP/3）；Caddy 需要 TCP 80/443 完成
  ACME 验证和 HTTPS；
- 主机剩余磁盘足以保存 SQLite 数据库、Caddy 证书和容器镜像。

不要为了部署而关闭整机防火墙或直接公网发布 8787 端口。

### 2.2 无公网 IP 的 NAS / 家庭服务器

家庭宽带处于 CGNAT、运营商封 80/443、或不想开放路由器端口时，不要让脚本强行申请公网
证书。使用 `--local-only` 启动仅监听 `127.0.0.1` 的中继，再选择一条受控 HTTPS 通道：

- **Tailscale Serve**：所有设备加入同一 tailnet，通过私有网络访问 NAS；只适合自己的设备，
  不是公开服务。
- **Cloudflare Tunnel 等命名隧道**：把公网 HTTPS 主机名转发到 `http://127.0.0.1:8787`；
  需要用户自己的 Cloudflare 账号和域名。
- **已有反向代理**：Caddy/Nginx 已提供有效 TLS 时，转发到 `127.0.0.1:8787`。

这三种方式都能复用同一 Docker 服务端；区别只在 TLS 入口，不改变设备配对和端到端加密。

## 3. 一键部署脚本

仓库提供 `scripts/deploy-server.sh`，负责生成非敏感部署配置、启动 Docker Compose、等待
健康检查，并给出客户端设置步骤。先克隆仓库，在仓库根目录执行：

```sh
./scripts/deploy-server.sh --domain sync.example.com
```

可选参数：

- `--port 8787`：本机回环端口，默认 8787；不能使用 80/443；
- `--dry-run`：只校验参数和 Compose 配置并打印计划，不写文件、不启动容器；
- `--skip-public-check`：启动后不主动探测公网 HTTPS，适合 NAT 回流、DNS 尚未生效或
  自动化部署；仍需按第 3.1 节从外部验证 HTTPS；
- `--local-only`：只启动中继并绑定 `127.0.0.1:<port>`，不启动 Caddy；
- `-h` / `--help`：查看说明。

脚本执行的步骤：

1. 检查 Docker daemon 与 Compose v2；
2. 校验域名格式，拒绝 `localhost`、`.local` 等不能获得公网证书的名称；
3. 把域名和端口写入 `deploy/.env`（只含公开配置，不含密钥）；
4. 运行 `docker compose ... config` 校验合并后的配置；
5. 构建并启动 `server`；域名模式额外启动 `caddy`；
6. 等待中继容器健康检查通过；
7. 域名模式下尝试访问 `https://<domain>/healthz`，并明确提示是否已可从本机访问。

部署完成后，在客户端服务器地址填写 `https://sync.example.com`。如果脚本提示 HTTPS 尚未
可达，先检查 DNS 和 TCP 80/443，不要改用明文 HTTP 对外暴露。

### 3.1 验证部署

在服务器主机执行：

```sh
curl -fsS http://127.0.0.1:8787/readyz
curl -fsS https://sync.example.com/healthz
curl -fsS https://sync.example.com/readyz
curl -fsS https://sync.example.com/api/v1/meta
```

预期：

- `/healthz` 返回服务名、版本和协议版本；
- `/readyz` 返回 `{"status":"ready","database":"ok"}`；
- `/api/v1/meta` 中 `"clipboard_sync": true`、`"rime_dictionary_sync": false`。

`/ws` 是 WebSocket 入口，不是普通 GET JSON 接口；浏览器直接打开看到握手错误并不代表
服务未启动，应以客户端连接结果或服务端日志为准。

## 4. NAS、无公网 IP 与隧道接入

### 4.1 先启动本机中继

```sh
./scripts/deploy-server.sh --local-only --port 8787
```

此时只监听 `http://127.0.0.1:8787`；外部设备还不能直接访问。接下来任选其一。

### 4.2 Tailscale Serve

在 NAS 和所有需要同步的设备上安装并登录同一 tailnet，在 NAS 上启用 HTTPS 后执行：

```sh
tailscale serve --bg http://127.0.0.1:8787
tailscale serve status
```

把 `tailscale serve status` 显示的 HTTPS 地址填入客户端。注意：

- 只有加入该 tailnet 的设备能访问；家庭成员如果不在 tailnet，需要另行接入；
- 不在局域网时也必须能连上 Tailscale，直连或 DERP 中继由 Tailscale 负责；
- 不要把 Tailscale 地址当成公开公网地址分享。

以当前 Tailscale 官方文档为准：<https://tailscale.com/kb/1312/serve>。

### 4.3 Cloudflare Tunnel

适合希望使用自己的公网域名、但家庭网络没有公网 IP 的情况。使用**命名隧道**，不要用
临时 Quick Tunnel 作为长期地址：

1. 按 Cloudflare 文档安装 `cloudflared` 并登录：`cloudflared tunnel login`；
2. 创建隧道：`cloudflared tunnel create rimeflow`，记下返回的 Tunnel UUID；
3. 创建配置文件（路径和 UUID 以实际为准），例如：

```yaml
tunnel: <TUNNEL-UUID>
credentials-file: /etc/cloudflared/<TUNNEL-UUID>.json
ingress:
  - hostname: sync.example.com
    service: http://127.0.0.1:8787
  - service: http_status:404
```

4. 为域名添加路由：

```sh
cloudflared tunnel route dns rimeflow sync.example.com
```

5. 以前台方式验证后再按系统服务方式运行：

```sh
cloudflared tunnel --config /etc/cloudflared/config.yml run rimeflow
```

TLS 由 Cloudflare 边缘终止，回源到本机 `127.0.0.1:8787`；WebSocket 可正常代理。以
Cloudflare 官方文档为准：<https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/>。
不要把本机 8787 直接映射到公网来代替隧道。

### 4.4 已有 Nginx 反向代理

服务端已经支持 WebSocket；Nginx 需要保留升级头并设置足够长的读超时：

```nginx
server {
    listen 443 ssl http2;
    server_name sync.example.com;

    # 在这里配置有效证书和 TLS 参数。

    location / {
        proxy_pass http://127.0.0.1:8787;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-Proto https;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection "upgrade";
        proxy_read_timeout 75s;
    }
}
```

代理层应限制请求体大小并关闭对敏感路径的访问日志记录或确保日志不包含认证头与请求体。
无需把 `RIMEFLOW_PORT` 改成公网监听。

## 5. 手动 Docker Compose

不想用脚本时仍可手动部署。基础服务只发布到回环地址：

```sh
cp .env.example .env
docker compose config
docker compose up --build -d
curl http://127.0.0.1:8787/healthz
curl http://127.0.0.1:8787/readyz
```

使用仓库自带 Caddy：

```sh
RIMEFLOW_DOMAIN=sync.example.com RIMEFLOW_PORT=8787 \
  docker compose -f compose.yaml -f deploy/compose.yaml up --build -d
```

`deploy/compose.yaml` 让 Caddy 接管 80/443，Caddy 通过 Compose 内部网络访问
`server:8787`，服务端本身仍只绑定 `127.0.0.1:8787`。

服务端容器设置：

- 非 root `node` 用户；
- 根文件系统只读；
- `/data` 使用持久卷，`/tmp` 使用 tmpfs；
- 删除全部 Linux capability；
- `no-new-privileges`。

## 6. 配置与数据

### 6.1 环境变量

| 变量 | 默认 | 说明 |
| --- | --- | --- |
| `RIMEFLOW_HOST` | `127.0.0.1`（容器内 `0.0.0.0`） | 监听地址 |
| `RIMEFLOW_PORT` | `8787` | 服务端监听端口；脚本使用的是宿主机回环端口 |
| `RIMEFLOW_DATA_DIR` | `./data`（容器内 `/data`） | SQLite 数据目录 |
| `RIMEFLOW_DEPLOY_MODE` | 脚本生成 | `caddy` 或 `local`，只供管理命令参考 |
| `RIMEFLOW_DOMAIN` | 无 | 域名模式必填，供 Caddy 站点和 Compose 配置使用 |

设备令牌、私钥、配对秘密和邀请密钥由客户端生成并保存在客户端安全存储；服务端只保存令牌
哈希和验证所需材料，不需要 `.env` 中的管理密码。不要把真实秘密写入 Compose、`.env`、
镜像或日志。

### 6.2 数据卷

- `rimeflow-data` 挂载到 `/data`，SQLite 文件为 `/data/rimeflow.sqlite`；
- Caddy 证书和配置分别保存在 `rimeflow-caddy-data`、`rimeflow-caddy-config`；
- 数据库迁移随服务端版本向前执行。升级前先备份，不要在服务运行时直接复制
  `rimeflow.sqlite`、`-wal`、`-shm` 做备份。

## 7. 日常运维

### 7.1 更新版本

```sh
git pull --ff-only
./scripts/deploy-server.sh --domain sync.example.com
```

`local-only` 模式把最后一行换成 `./scripts/deploy-server.sh --local-only`。脚本会重建镜像、
启动现有数据卷，不会删除设备配对或离线队列。更新前仍应先备份；`git pull` 前确保本地没有
会被覆盖的未提交改动。

### 7.2 查看日志

```sh
docker compose --env-file deploy/.env -f compose.yaml -f deploy/compose.yaml logs -f server caddy
```

`--local-only` 部署省略 `-f deploy/compose.yaml` 和 `caddy`。日志不应包含剪贴板明文、令牌
或密钥；如发现泄露，应停止服务并检查日志配置。

### 7.3 停止与数据保留

```sh
docker compose --env-file deploy/.env -f compose.yaml -f deploy/compose.yaml down
```

`down` 只移除容器和网络，命名卷默认保留；重新启动后配对与离线队列仍在。只有明确需要
删除全部服务端数据时，才由用户确认后删除对应数据卷，并同时在各客户端重置同步配对。

### 7.4 一致性备份

先确认容器正在运行，再通过 SQLite 在线备份 API 生成快照，复制完成后保留 0600 权限：

```sh
CID="$(docker compose --env-file deploy/.env -f compose.yaml -f deploy/compose.yaml ps -q server)"
docker compose --env-file deploy/.env -f compose.yaml -f deploy/compose.yaml exec -T server \
  node --input-type=module -e \
  "import Database from 'better-sqlite3'; const db = new Database('/data/rimeflow.sqlite', { readonly: true }); await db.backup('/tmp/rimeflow-backup.sqlite'); db.close();"
BACKUP="$PWD/rimeflow-backup-$(date +%Y%m%d-%H%M%S).sqlite"
docker cp "$CID:/tmp/rimeflow-backup.sqlite" "$BACKUP"
chmod 600 "$BACKUP"
```

备份文件包含密文消息、设备/组元数据和令牌哈希，仍应按敏感数据保护。恢复前必须停止服务，
保留当前数据卷的回滚副本，删除与新主库不匹配的旧 `-wal`/`-shm` 文件，再替换主库并运行
`/readyz` 与设备认证回归。仓库当前不提供一键恢复脚本，避免误覆盖正在使用的数据。

### 7.5 清理与保留

- 过期消息、邀请和待确认请求由服务端每 5 分钟清理；
- 撤销设备会使其令牌失效、清理待投递消息并增加组 epoch；
- TTL 默认 7 天，客户端离线超过 TTL 后消息可能已不存在，界面不得伪装成功；
- 服务不可用时本机输入、剪贴板和已送达历史仍可用，服务恢复后客户端按本地队列补发。

## 8. 故障排查

| 现象 | 可能原因 | 处理 |
| --- | --- | --- |
| 浏览器访问域名返回证书错误 | DNS 未指向主机、80/443 被防火墙阻止、已有服务占用端口 | 检查 DNS 与端口占用；查看 Caddy 日志；不要关闭 TLS |
| 脚本提示 `cannot connect to Docker daemon` | 当前用户无 Docker 权限或服务未启动 | 使用有权限的系统账户或按主机发行版配置 Docker |
| `https://域名/healthz` 不通但本机 `/readyz` 正常 | 路由器/NAT 未转发、Caddy 未启动、DNS 缓存 | 检查端口映射和 Caddy 日志；用 `--local-only` 配隧道 |
| `/readyz` 返回 503 | 数据卷不可写、SQLite 损坏或初始化失败 | 查看 server 日志；先备份卷，不要删除数据库 |
| 客户端一直重连 | 地址/证书错误、代理未转发 WebSocket、系统时间偏差 | 用 `curl` 检查 HTTPS；确认代理保留 Upgrade；校对时间 |
| 配对后没有同步 | 同步默认关闭；只完成配对不会自动传剪贴板 | 在客户端手动开启“启用剪贴板同步” |
| 远端内容没有覆盖剪贴板 | 自动写入默认关闭，或本机已有更新复制 | 这是预期保护；需要时手动从历史粘贴 |
| Tailscale 地址能访问但外部设备不行 | 外部设备未加入 tailnet | 改用命名隧道或向设备加入同一 tailnet |

## 9. 安全与资源说明

- 服务端只看到密文和最少路由元数据；TLS 与端到端加密是两层独立保护。
- 生产环境使用 HTTPS/WSS，客户端 Release 不应降级到明文 HTTP。
- 仅暴露 TLS 入口 80/443；不要把 8787 映射到公网。上游服务端容器默认只绑定回环地址。
- 定期更新主机、Docker、Caddy 和 RimeFlow 服务端镜像，并限制 SSH 与 Docker 权限。
- 服务端没有官方实例兜底；容量取决于每台用户自建节点上的设备数与转发量，不存在单个官方
  中继集中承载所有用户的问题。
- 参考资源目标是低配置单机（约 1 核 1 GB 起），但本仓库**尚未完成真实压测**；实际内存、
  并发连接和 SQLite 写入能力需在目标设备上验证，不应把估算当作已验证容量。

## 10. 当前验证状态

- 服务端协议 v1 的自动化测试、类型检查和构建由 `server/` 测试命令覆盖；详见
  [testing.md](testing.md)。
- `scripts/deploy-server.sh` 已通过 `bash -n` 语法检查，以及 `--help`、`--domain`/
  `--local-only --dry-run` 参数检查。
- 当前开发机没有 Docker，因此 `deploy/compose.yaml`、Caddy 配置和脚本的真实 VPS/NAS
  启动流程尚未在本机实际执行；需要在目标主机上按第 3 节验证后再视为已实测。
- 局域网直连已实现共享核心、C ABI、macOS/Windows 配对窗口与直连线程，并在 Mac↔Windows
  完成无服务器配对 + 双向直连的 C ABI 真机验证；Windows 安装脚本加入仅 `Private` 配置的
  TCP 49871 / UDP 49872 规则（`makensis /PPO` 通过，未打包实装验证）；mDNS/手动地址、
  Android 与完整点击式 UI 端到端验收仍待完成，详见 [lan-direct-sync.md](lan-direct-sync.md)。
