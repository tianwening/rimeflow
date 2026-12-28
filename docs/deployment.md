# RimeFlow Server 部署

## 1. Phase 0 范围

服务端骨架采用 TypeScript、Hono、Node.js、WebSocket、`better-sqlite3`/SQLite 和 Docker Compose。
当前只有：

- `/healthz`：进程存活；
- `/readyz`：SQLite 可读；
- `/api/v1/meta`：版本/能力声明；
- `/ws`：明确返回同步未实现并关闭连接。

不要将 Phase 0 服务端用于真实同步或敏感数据。

## 2. 部署形态与资源目标

### 2.1 部署形态

RimeFlow 不强制官方中心云；服务端是用户可自部署的盲中继与密文离线邮箱：

- **自托管 VPS**：Phase 1 推荐形态，适合跨网络多设备 7x24 在线；通过 Caddy/Nginx 提供
  HTTPS/WSS，客户端在设置中填写自己的服务地址。
- **NAS / 家庭服务器 / 旧电脑**：运行同一 Docker Compose；没有公网 IP 时可通过私有组网
  （如 Tailscale）或受控隧道暴露 HTTPS/WSS，不要求开放裸端口。
- **纯局域网直连（Phase 5）**：同一网络内 mDNS 发现并直接同步，不需要云服务器。
- **可选官方/第三方托管实例（未来）**：只是同一套开源服务端的另一个部署，不是使用同步的
  前提；客户端不绑定官方域名。
- **完全离线**：不部署服务端，所有本地输入、剪贴板历史和本地词库功能正常。

服务端不保存剪贴板或词库明文，也不应作为唯一主副本；它只保存路由元数据、设备/组权限与
有 TTL 的密文离线消息。详见 [architecture.md](architecture.md) 与
[security-design.md](security-design.md)。

### 2.2 资源目标

- 参考目标：1 核 1 GB 至 2 核 2 GB 的低配置 VPS。
- 第一阶段避免 Redis、消息队列、微服务和 Kubernetes。
- 实际内存、CPU、并发连接、SQLite 写入和消息积压能力必须在 Phase 1 压测后写入文档。

## 3. Docker Compose

根目录 `compose.yaml` 默认仅将端口绑定到 `127.0.0.1`，由反向代理提供 TLS：

```sh
cp .env.example .env
docker compose config
docker compose up --build -d
curl http://127.0.0.1:8787/healthz
curl http://127.0.0.1:8787/readyz
```

容器安全设置：

- 非 root `node` 用户；
- 根文件系统只读；
- 仅 `/data` 为持久卷、`/tmp` 为临时卷；
- 删除全部 Linux capability；
- `no-new-privileges`。

## 4. 环境变量

| 变量 | 默认 | 说明 |
| --- | --- | --- |
| `RIMEFLOW_HOST` | `127.0.0.1` | 本地监听地址；容器内为 `0.0.0.0` |
| `RIMEFLOW_PORT` | `8787` | 容器内监听端口 |
| `RIMEFLOW_DATA_DIR` | `./data` | SQLite 数据目录 |

未来敏感配置必须通过 Secrets 注入，不写进镜像、Compose 文件或日志。

## 5. Caddy 反向代理

示例：

```caddyfile
sync.example.com {
    encode zstd gzip
    reverse_proxy 127.0.0.1:8787
}
```

Caddy 自动管理 TLS 并支持 WebSocket 代理。部署前确认域名、防火墙、自动续期和访问日志策略；
访问日志不得记录敏感查询参数或认证令牌。

## 6. Nginx 反向代理

示例：

```nginx
server {
    listen 443 ssl http2;
    server_name sync.example.com;

    # 在这里配置受信任的 TLS 证书和协议。

    location / {
        proxy_pass http://127.0.0.1:8787;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-Proto https;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection "upgrade";
        proxy_read_timeout 70s;
    }
}
```

实际配置应启用安全 TLS、合理限流和请求体大小限制；`Connection` 应只在升级请求时设置为
`upgrade`。

## 7. 数据目录与迁移

- Compose 使用命名卷 `rimeflow-data` 挂载到 `/data`。
- Phase 0 只有迁移表和元数据；仍建议限制卷权限。
- 后续业务数据库必须先备份再升级镜像，迁移只向前执行并记录版本。
- 不在运行中的 SQLite 文件上做不一致的普通复制。

## 8. 备份与恢复

### 8.1 正式实现要求

Phase 1 增加应用内在线备份/恢复命令或受认证管理 API：

- 使用 SQLite 在线备份或事务一致性快照；
- 备份可带加密并设置保留数量；
- 恢复前停止写入、校验 schema 版本并保存当前库回滚点；
- 恢复后运行完整性与设备认证测试。

### 8.2 Phase 0 验证

Phase 0 数据可丢弃时，可由运维者停止服务后对数据卷做文件级备份；恢复时使用原属主和权限。
不要依赖在数据库活跃写入时直接复制 `.sqlite`、`-wal`、`-shm` 文件。

## 9. 清理、保留与撤销

Phase 1 必须提供：

- 过期离线消息和配对邀请清理；
- 已撤销设备的令牌、会话和待投递消息清理；
- 设备组删除及用户数据删除；
- 清理任务的可观测指标和失败重试，不在日志中记录密文或明文。

## 10. 监控与故障排查

- 使用 `/healthz` 检查进程，使用 `/readyz` 检查数据库。
- 记录非敏感指标：连接数、队列数、延迟、错误码、磁盘和 SQLite 状态。
- 不在访问日志和错误日志中输出认证秘密、完整密文或正文。
- 服务端停止时，客户端仍需保持本地输入和剪贴板历史可用，并在恢复后补发。
- 部署变更前建立资源基线；1 核 1 GB 是否足够必须由实际压测确认。
