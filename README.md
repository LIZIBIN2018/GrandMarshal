# GrandMarshal

一个用 Rust 编写的 [generals.io](https://generals.io) AI 对战 Bot，支持强化学习训练、自动匹配对战和实时可视化。

## 状态

开发中

## 功能特性

- **自动对战** - 支持 1v1、FFA、2v2 全部游戏模式
- **回放系统** - 从 S3 拉取对局回放，解析并导出训练数据
- **AI 决策** - 内置规则策略 + ONNX 强化学习推理
- **Web 可视化** - 实时游戏状态显示和回放播放器
- **Python 训练** - PyTorch 训练脚本，导出 ONNX 模型供 Rust 推理

## 系统要求

- **Rust** >= 1.70 (推荐使用 rustup 安装)
- **Python** >= 3.8 (用于强化学习训练)
- **操作系统** - Windows / Linux / macOS

## 项目结构

```
GrandMarshal/
├── Cargo.toml                 # Rust 项目依赖配置
├── src/
│   ├── main.rs               # 命令行入口 (play/replay/train/web)
│   ├── lib.rs                # 库导出
│   ├── config.rs             # 配置管理
│   ├── protocol/             # Socket.IO 协议
│   │   ├── mod.rs            # 模块导出
│   │   ├── messages.rs       # 消息类型定义
│   │   └── codec.rs          # 编解码与差量更新
│   ├── game/                 # 游戏状态
│   │   ├── mod.rs            # 模块导出
│   │   ├── map.rs            # 地图数据结构
│   │   ├── state.rs          # 游戏状态管理
│   │   └── update.rs         # 状态更新逻辑
│   ├── client/               # Bot 客户端
│   │   ├── mod.rs            # 模块导出
│   │   ├── connection.rs     # Socket.IO 连接
│   │   └── bot.rs            # Bot 主循环
│   ├── ai/                   # AI 决策引擎
│   │   ├── mod.rs            # 模块导出
│   │   ├── action.rs         # 动作定义
│   │   ├── rule_based.rs     # 规则策略 (扩张/防守/进攻)
│   │   └── rl_inference.rs   # ONNX 模型推理接口
│   ├── replay/               # 回放系统
│   │   ├── mod.rs            # 模块导出
│   │   ├── downloader.rs     # 从 S3 下载回放
│   │   ├── parser.rs         # .gior 文件解析
│   │   └── storage.rs        # 训练数据导出
│   └── web/                  # Web 可视化
│       ├── mod.rs            # 模块导出
│       ├── server.rs         # Axum HTTP 服务器
│       ├── ws_handler.rs     # WebSocket 实时推送
│       └── api.rs            # REST API 端点
├── static/                   # 前端静态文件
│   ├── index.html            # 主页面
│   ├── style.css             # 样式表
│   └── js/
│       ├── websocket.js      # WebSocket 客户端
│       ├── game_renderer.js  # Canvas 地图渲染
│       ├── replay_player.js  # 回放播放器
│       └── main.js           # 前端入口
├── python/                   # Python 强化学习
│   ├── requirements.txt      # Python 依赖
│   ├── model.py              # 神经网络定义
│   ├── train.py              # 训练脚本
│   └── export_onnx.py        # ONNX 模型导出
├── models/                   # ONNX 模型存放目录
└── data/
    ├── replays/              # 下载的回放文件
    └── training/             # 导出的训练数据
```

## 依赖说明

### Rust 依赖 (Cargo.toml)

| 依赖 | 版本 | 用途 |
|------|------|------|
| `tokio` | 1.35 | 异步运行时 |
| `rust_socketio` | 0.6 | Socket.IO 客户端 |
| `serde` / `serde_json` | 1.0 | JSON 序列化 |
| `reqwest` | 0.11 | HTTP 客户端 (下载回放) |
| `axum` | 0.7 | Web 框架 |
| `tower-http` | 0.5 | HTTP 中间件 (静态文件/CORS) |
| `ndarray` | 0.15 | 多维数组 (状态向量) |
| `tracing` | 0.1 | 日志系统 |
| `clap` | 4.4 | 命令行解析 |
| `flate2` | 1.0 | Gzip 解压 (回放文件) |
| `rand` | 0.8 | 随机数 (策略探索) |

### Python 依赖 (python/requirements.txt)

```
torch>=2.0.0
numpy>=1.24.0
onnx>=1.14.0
onnxruntime>=1.15.0
tensorboard>=2.13.0
tqdm>=4.65.0
```

## 快速开始

### 1. 编译项目

```bash
# 克隆项目
git clone <repository-url>
cd GrandMarshal

# 编译 Release 版本
cargo build --release
```

### 2. 运行 Bot

```bash
# 启动 FFA 模式对战 (规则策略)
cargo run --release -- play --name MyBot --mode ffa --strategy rule

# 启动 1v1 对战
cargo run --release -- play --name MyBot --mode duel --strategy rule

# 启动 2v2 团队战
cargo run --release -- play --name MyBot --mode team --strategy rule

# 使用强化学习模型
cargo run --release -- play --name MyBot --mode ffa --strategy rl --model models/policy.onnx
```

### 3. 回放管理

```bash
# 下载单个回放
cargo run --release -- replay download <REPLAY_ID>

# 下载回放示例
cargo run --release -- replay download SgR2IQHR3

# 解析本地回放
cargo run --release -- replay parse data/replays/SgR2IQHR3.gior
```

### 4. 训练数据生成

```bash
# 处理所有回放，生成训练数据
cargo run --release -- train --output data/training/dataset.json
```

### 5. Web 可视化

```bash
# 启动 Web 服务器
cargo run --release -- web --port 8080

# 然后访问 http://localhost:8080
```

## 开发指南

### 项目架构

```
┌─────────────────────────────────────────────────────────────┐
│                        main.rs                               │
│                   (CLI 命令分发)                              │
└─────────────────────────────────────────────────────────────┘
                              │
        ┌─────────────────────┼─────────────────────┐
        ▼                     ▼                     ▼
┌───────────────┐     ┌───────────────┐     ┌───────────────┐
│    client/    │     │    replay/    │     │     web/      │
│  (Bot 客户端)  │     │  (回放系统)   │     │  (可视化)     │
└───────────────┘     └───────────────┘     └───────────────┘
        │                     │                     │
        └─────────────────────┼─────────────────────┘
                              ▼
                    ┌───────────────┐
                    │    game/      │
                    │  (游戏状态)   │
                    └───────────────┘
                              │
        ┌─────────────────────┼─────────────────────┐
        ▼                     ▼                     ▼
┌───────────────┐     ┌───────────────┐     ┌───────────────┐
│   protocol/   │     │      ai/      │     │    config     │
│ (消息编解码)   │     │  (AI 策略)    │     │   (配置)      │
└───────────────┘     └───────────────┘     └───────────────┘
```

### 核心模块说明

#### protocol/ - 协议层

处理与 generals.io 服务器的 Socket.IO 通信：

- `messages.rs` - 定义所有消息类型 (`GameStart`, `GameUpdate`, `GameOver` 等)
- `codec.rs` - 消息编解码，包括差量更新算法

```rust
// 示例：解码差量更新
let new_terrain = decode_diff(&old_terrain, &diff);
```

#### game/ - 游戏状态

维护完整的游戏状态：

- `map.rs` - `GameMap` 结构，包含地形、军队、城市、将军位置
- `state.rs` - `GameState` 包装，管理玩家信息和回合数
- `update.rs` - 应用服务器更新到本地状态

```rust
// 示例：应用更新
apply_update(&mut game_state, &update_message);
```

#### ai/ - AI 决策

- `action.rs` - 定义 `Action` (移动方向) 和评分系统
- `rule_based.rs` - 基于规则的启发式策略
- `rl_inference.rs` - ONNX 模型推理接口

```rust
// 示例：获取 AI 动作
let strategy = RuleBasedStrategy::new();
if let Some(action) = strategy.decide(&game_state) {
    // 执行动作
}
```

#### client/ - Bot 客户端

- `connection.rs` - Socket.IO 连接管理
- `bot.rs` - Bot 主循环，协调游戏流程

#### replay/ - 回放系统

- `downloader.rs` - 从 S3 下载 `.gior` 文件
- `parser.rs` - 解析回放，还原游戏状态序列
- `storage.rs` - 导出训练数据格式

#### web/ - Web 可视化

- `server.rs` - Axum 服务器配置
- `ws_handler.rs` - WebSocket 实时推送游戏状态
- `api.rs` - REST API (状态查询、回放列表等)

### 添加新的 AI 策略

1. 在 `src/ai/` 创建新文件，如 `my_strategy.rs`
2. 实现 `Strategy` trait：

```rust
use crate::ai::{Action, Strategy};
use crate::game::GameState;

pub struct MyStrategy {
    // 策略参数
}

impl Strategy for MyStrategy {
    fn decide(&self, state: &GameState) -> Option<Action> {
        // 你的决策逻辑
        todo!()
    }
    
    fn name(&self) -> &str {
        "my_strategy"
    }
}
```

3. 在 `src/ai/mod.rs` 中导出
4. 在 `src/main.rs` 中注册策略选项

### 调试技巧

```bash
# 启用详细日志
RUST_LOG=debug cargo run -- play --name TestBot --mode ffa

# 仅显示特定模块日志
RUST_LOG=grand_marshal::ai=debug cargo run -- play --name TestBot --mode ffa

# 查看所有日志
RUST_LOG=trace cargo run -- play --name TestBot --mode ffa
```

## 强化学习训练

### 1. 准备训练数据

```bash
# 下载多个回放
for id in SgR2IQHR3 AbC1DeF2G HiJ3KlM4N; do
    cargo run --release -- replay download $id
done

# 生成训练数据
cargo run --release -- train --output data/training/dataset.json
```

### 2. 安装 Python 依赖

```bash
cd python
pip install -r requirements.txt
```

### 3. 训练模型

```bash
python train.py \
    --data ../data/training/dataset.json \
    --epochs 100 \
    --batch-size 64 \
    --lr 0.001 \
    --output ../models/policy.pt
```

### 4. 导出 ONNX

```bash
python export_onnx.py \
    --checkpoint ../models/policy.pt \
    --output ../models/policy.onnx
```

### 5. 使用训练好的模型

```bash
cargo run --release -- play \
    --name RLBot \
    --mode ffa \
    --strategy rl \
    --model models/policy.onnx
```

## API 参考

### REST API

| 端点 | 方法 | 描述 |
|------|------|------|
| `GET /api/status` | GET | Bot 当前状态 |
| `GET /api/game` | GET | 当前游戏状态 |
| `GET /api/replays` | GET | 回放列表 |
| `GET /api/replays/:id` | GET | 获取指定回放 |
| `POST /api/bot/start` | POST | 启动 Bot |
| `POST /api/bot/stop` | POST | 停止 Bot |

### WebSocket 消息

连接到 `ws://localhost:8080/ws` 后会收到以下消息：

```json
// 游戏状态更新
{
    "type": "game_state",
    "data": {
        "turn": 100,
        "player_index": 0,
        "map": { ... }
    }
}

// Bot 状态变更
{
    "type": "bot_status",
    "data": {
        "connected": true,
        "in_game": true,
        "game_mode": "ffa"
    }
}
```

## 注意事项

1. **Socket.IO 集成** - 当前实现是简化版本，完整功能需要正确处理 rust_socketio 的异步回调
2. **ONNX Runtime** - 需要在系统上安装 ONNX Runtime 库才能使用 RL 推理
3. **API 限制** - generals.io 没有公开的回放列表 API，需要手动获取回放 ID
4. **账号管理** - 使用 Bot 时建议创建专用账号

## 许可证

MIT License

## 贡献

欢迎提交 Issue 和 Pull Request！

