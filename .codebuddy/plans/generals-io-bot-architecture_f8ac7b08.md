---
name: generals-io-bot-architecture
overview: 设计一个 Rust 实现的 generals.io 对战 Bot 框架，包含：游戏客户端核心（WebSocket 通信）、回放系统、强化学习推理引擎、Web 可视化界面。优先实现自动匹配对战功能。
todos:
  - id: setup-dependencies
    content: 配置 Cargo.toml 添加所有必需依赖（tokio, rust_socketio, serde, axum, ort, reqwest, tracing）
    status: completed
  - id: protocol-module
    content: 实现 protocol 模块：定义 Socket.IO 消息类型和编解码逻辑
    status: completed
    dependencies:
      - setup-dependencies
  - id: game-state
    content: 实现 game 模块：GameState、GameMap 数据结构和差量更新逻辑
    status: completed
    dependencies:
      - protocol-module
  - id: client-connection
    content: 实现 client 模块：Socket.IO 连接管理和 Bot 主循环，支持自动加入匹配
    status: completed
    dependencies:
      - game-state
  - id: rule-ai
    content: 实现 ai 模块：规则策略（扩张/防守/进攻）和 Action 定义
    status: completed
    dependencies:
      - game-state
  - id: replay-system
    content: 实现 replay 模块：回放下载、解析和存储，导出训练数据格式
    status: completed
    dependencies:
      - game-state
  - id: web-server
    content: 实现 web 模块：Axum 服务器、WebSocket 推送和 REST API
    status: completed
    dependencies:
      - game-state
  - id: frontend-ui
    content: 实现前端可视化：Canvas 地图渲染、WebSocket 实时更新、回放播放器
    status: completed
    dependencies:
      - web-server
  - id: rl-inference
    content: 实现 ONNX 模型推理：加载模型、状态向量化、动作输出
    status: completed
    dependencies:
      - rule-ai
  - id: python-training
    content: 编写 Python 训练脚本：模型定义、训练循环、ONNX 导出
    status: completed
    dependencies:
      - replay-system
---

## 产品概述

GrandMarshal 是一个用 Rust 编写的 generals.io 游戏 AI Bot，能够自动加入在线匹配与真人玩家对战，同时支持对局回放数据拉取用于强化学习训练，并提供 Web 界面实时可视化游戏状态和回放。

## 核心功能

1. **自动匹配对战**：通过 WebSocket 连接 generals.io 服务器，自动加入 1v1、FFA、2v2 等模式的匹配队列，实现全自动对战
2. **回放数据拉取与管理**：从 S3 下载对局回放文件（.gior 格式），解析并存储为训练数据格式，供强化学习使用
3. **AI 决策引擎**：支持规则策略和 ONNX 模型推理两种模式，可加载 Python 训练的强化学习模型
4. **Web 可视化界面**：提供浏览器访问的实时对局可视化，支持查看正在进行的对战和历史回放

## 技术栈

### 核心依赖

- **异步运行时**: `tokio` - Rust 异步生态标准
- **WebSocket/Socket.IO**: `rust_socketio` - 与 generals.io 服务器通信
- **序列化**: `serde` + `serde_json` - 游戏数据解析
- **HTTP 客户端**: `reqwest` - 回放文件下载
- **Web 框架**: `axum` - 可视化 Web 服务
- **模型推理**: `ort` (ONNX Runtime) - 加载 Python 训练的 RL 模型
- **日志**: `tracing` - 结构化日志

### 前端可视化

- HTML5 Canvas 渲染游戏地图
- WebSocket 实时推送游戏状态
- 原生 JavaScript，无需复杂框架

### 强化学习架构

- **训练端 (Python)**: PyTorch 训练，导出 ONNX 模型
- **推理端 (Rust)**: ort 加载 ONNX 模型执行推理
- **数据桥接**: 统一的状态向量和动作空间定义

## 实现方案

### 整体策略

采用模块化分层架构，核心游戏逻辑与 IO/UI 解耦。Bot 客户端作为独立服务运行，通过内部消息通道与可视化模块通信。

### 关键技术决策

1. **选用 rust_socketio**: generals.io 使用 Socket.IO 协议，rust_socketio 提供原生支持，比手动实现 WebSocket + Socket.IO 握手更可靠
2. **axum 作为 Web 框架**: 与 tokio 生态无缝集成，性能优秀，API 简洁
3. **ONNX 作为模型交换格式**: Python 训练灵活，Rust 推理高效，ONNX 是成熟的跨语言方案
4. **状态采用差量更新**: generals.io 服务器发送差量数据，客户端需维护完整地图状态

### 游戏通信协议

```
连接流程:
1. 连接 wss://ws.generals.io/socket.io/
2. 发送 set_username 设置 Bot 名称
3. 发送 join_* 加入对应模式队列
4. 接收 game_start 开始游戏
5. 循环接收 game_update，发送 attack 指令
6. 接收 game_over 结束
```

## 实现要点

### 性能考虑

- 游戏更新频率约 500ms/回合，计算压力不大
- 地图状态使用扁平数组存储，避免频繁内存分配
- 模型推理需控制在 100ms 内完成

### 可靠性

- WebSocket 断线自动重连机制
- 游戏状态校验，防止数据不一致
- 回放下载失败重试

## 架构设计

### 系统架构图

```mermaid
graph TB
    subgraph "GrandMarshal Bot"
        Client[Bot Client]
        GameState[Game State Manager]
        AI[AI Engine]
        ReplayMgr[Replay Manager]
    end

    subgraph "AI Engine"
        RuleAI[Rule-based Strategy]
        RLAI[RL Model Inference]
    end

    subgraph "Web Visualization"
        WebServer[Axum Server]
        WSHub[WebSocket Hub]
        Frontend[HTML5 Canvas UI]
    end

    GeneralsIO[generals.io Server]
    S3[AWS S3 Replays]
    
    Client <-->|Socket.IO| GeneralsIO
    Client --> GameState
    GameState --> AI
    AI --> Client
    
    ReplayMgr -->|HTTP| S3
    ReplayMgr --> GameState
    
    GameState -->|状态推送| WSHub
    WSHub <-->|WebSocket| Frontend
    WebServer --> Frontend
```

### 核心模块

- **protocol**: generals.io 协议定义与解析
- **client**: Socket.IO 客户端，处理连接和消息收发
- **game**: 游戏状态管理，地图更新逻辑
- **ai**: 决策引擎，支持规则和 RL 模型
- **replay**: 回放下载、解析、存储
- **web**: 可视化 Web 服务和 WebSocket 推送

## 目录结构

```
GrandMarshal/
├── Cargo.toml                    # [MODIFY] 添加项目依赖
├── src/
│   ├── main.rs                   # [MODIFY] 程序入口，命令行参数解析，启动各模块
│   ├── lib.rs                    # [NEW] 库根，导出公共模块
│   ├── config.rs                 # [NEW] 配置管理，Bot 名称、服务器地址、模式选择等
│   ├── protocol/
│   │   ├── mod.rs                # [NEW] 协议模块入口
│   │   ├── messages.rs           # [NEW] Socket.IO 消息类型定义（GameStart, GameUpdate, Attack 等）
│   │   └── codec.rs              # [NEW] 消息编解码，处理 generals.io 的差量更新格式
│   ├── client/
│   │   ├── mod.rs                # [NEW] 客户端模块入口
│   │   ├── connection.rs         # [NEW] Socket.IO 连接管理，自动重连，心跳保持
│   │   └── bot.rs                # [NEW] Bot 主循环，协调游戏流程（加入队列→对战→结束）
│   ├── game/
│   │   ├── mod.rs                # [NEW] 游戏模块入口
│   │   ├── state.rs              # [NEW] 游戏状态结构体，地图、玩家、回合数等
│   │   ├── map.rs                # [NEW] 地图数据结构，Tile 类型，坐标转换
│   │   └── update.rs             # [NEW] 状态更新逻辑，应用服务器差量数据
│   ├── ai/
│   │   ├── mod.rs                # [NEW] AI 模块入口，策略 trait 定义
│   │   ├── rule_based.rs         # [NEW] 规则策略实现（扩张、防守、进攻优先级）
│   │   ├── rl_inference.rs       # [NEW] ONNX 模型加载与推理，状态向量化
│   │   └── action.rs             # [NEW] 动作定义（移动方向、兵力分配）
│   ├── replay/
│   │   ├── mod.rs                # [NEW] 回放模块入口
│   │   ├── downloader.rs         # [NEW] 从 S3 下载 .gior 回放文件
│   │   ├── parser.rs             # [NEW] 解析回放格式，提取每回合状态
│   │   └── storage.rs            # [NEW] 回放数据本地存储，导出训练数据集
│   └── web/
│       ├── mod.rs                # [NEW] Web 模块入口
│       ├── server.rs             # [NEW] Axum HTTP 服务器，静态文件和 API
│       ├── ws_handler.rs         # [NEW] WebSocket 处理，实时推送游戏状态
│       └── api.rs                # [NEW] REST API（获取回放列表、Bot 状态等）
├── static/
│   ├── index.html                # [NEW] 可视化页面入口
│   ├── style.css                 # [NEW] 页面样式
│   └── js/
│       ├── game_renderer.js      # [NEW] Canvas 游戏渲染，地图绘制逻辑
│       ├── websocket.js          # [NEW] WebSocket 客户端，接收状态更新
│       └── replay_player.js      # [NEW] 回放播放控制（播放、暂停、进度条）
├── models/
│   └── .gitkeep                  # [NEW] 存放 ONNX 模型文件
├── data/
│   └── .gitkeep                  # [NEW] 存放回放数据和训练数据集
└── python/
    ├── requirements.txt          # [NEW] Python 训练依赖
    ├── train.py                  # [NEW] 强化学习训练脚本
    ├── model.py                  # [NEW] 神经网络模型定义
    └── export_onnx.py            # [NEW] 导出 ONNX 模型
```

## 关键代码结构

### 游戏状态核心结构

```rust
// src/game/state.rs
pub struct GameState {
    pub turn: u32,
    pub player_index: u8,
    pub map: GameMap,
    pub players: Vec<PlayerInfo>,
    pub game_over: bool,
}

pub struct GameMap {
    pub width: usize,
    pub height: usize,
    pub terrain: Vec<Tile>,      // 地形 (空地/山/城市/将军)
    pub armies: Vec<i32>,        // 兵力
    pub owners: Vec<i8>,         // 归属 (-1=无主)
}
```

### AI 策略 Trait

```rust
// src/ai/mod.rs
pub trait Strategy: Send + Sync {
    fn decide(&self, state: &GameState) -> Option<Action>;
}

// src/ai/action.rs
pub struct Action {
    pub from: (usize, usize),
    pub to: (usize, usize),
    pub is_half: bool,           // 是否只移动一半兵力
}
```

### Socket.IO 消息类型

```rust
// src/protocol/messages.rs
#[derive(Deserialize)]
pub struct GameUpdate {
    pub turn: u32,
    pub map_diff: Vec<i32>,      // 差量更新数据
    pub cities_diff: Vec<i32>,
}

#[derive(Serialize)]
pub struct Attack {
    pub start: usize,
    pub end: usize,
    pub is50: bool,
}
```