/**
 * Main application entry point
 */
document.addEventListener('DOMContentLoaded', () => {
    // Initialize components
    const canvas = document.getElementById('game-canvas');
    const renderer = new GameRenderer(canvas);
    const replayPlayer = new ReplayPlayer(renderer);
    const ws = new GameWebSocket();

    // UI elements
    const statusDot = document.querySelector('.status-dot');
    const statusText = document.querySelector('.status-text');
    const turnCounter = document.getElementById('turn-counter');
    const replayIdEl = document.getElementById('replay-id');
    const botStateEl = document.getElementById('bot-state');
    const playerStatsEl = document.getElementById('player-stats');
    const actionLogEl = document.getElementById('action-log');
    const replayListEl = document.getElementById('replay-list');
    const replayPlayerEl = document.getElementById('replay-player');

    // Mode: 'live' or 'replay'
    let currentMode = 'live';

    // WebSocket event handlers
    ws.handlers.onConnect = () => {
        updateStatus('connected', 'Connected');
    };

    ws.handlers.onDisconnect = () => {
        updateStatus('disconnected', 'Disconnected');
    };

    ws.handlers.onGameState = (state) => {
        if (currentMode === 'live') {
            renderer.setGameState(state);
            updateGameInfo(state);
            updatePlayerStats(state);
        }
    };

    ws.handlers.onGameStarted = ({ replay_id, player_index }) => {
        updateStatus('in-game', 'In Game');
        replayIdEl.textContent = `Replay: ${replay_id}`;
        addLog(`Game started! Playing as P${player_index}`, 'info');
        setMode('live');
    };

    ws.handlers.onGameEnded = ({ won, replay_id }) => {
        updateStatus('connected', 'Game Over');
        addLog(won ? '🎉 Victory!' : '💀 Defeated', 'info');
        if (replay_id) {
            addLog(`Replay: ${replay_id}`, 'info');
        }
    };

    ws.handlers.onActionTaken = ({ from, to, is_half }) => {
        addLog(`Attack: ${from} → ${to}${is_half ? ' (half)' : ''}`, 'attack');
        renderer.highlightAction(from, to);
    };

    ws.handlers.onBotStateChanged = (state) => {
        botStateEl.textContent = state;
    };

    ws.handlers.onError = (message) => {
        addLog(`Error: ${message}`, 'error');
    };

    // Helper functions
    function updateStatus(className, text) {
        statusDot.className = 'status-dot ' + className;
        statusText.textContent = text;
    }

    function updateGameInfo(state) {
        if (state) {
            turnCounter.textContent = `Turn: ${state.turn || 0}`;
            if (state.replay_id) {
                replayIdEl.textContent = `Replay: ${state.replay_id}`;
            }
        }
    }

    function updatePlayerStats(state) {
        if (!state || !state.players) {
            playerStatsEl.innerHTML = '';
            return;
        }

        const playerColors = ['#e94560', '#3498db', '#2ecc71', '#f39c12', '#9b59b6', '#1abc9c', '#e74c3c', '#34495e'];
        
        playerStatsEl.innerHTML = state.players.map((p, i) => `
            <div class="player-card ${p.dead ? 'dead' : ''}" style="border-color: ${playerColors[i]}">
                <div class="name">${p.username || `Player ${i}`} ${i === state.player_index ? '(You)' : ''}</div>
                <div class="stats">
                    Tiles: ${p.tiles} | Army: ${p.total_army}
                </div>
            </div>
        `).join('');
    }

    function addLog(message, type = 'info') {
        const entry = document.createElement('div');
        entry.className = `log-entry ${type}`;
        entry.textContent = `[${new Date().toLocaleTimeString()}] ${message}`;
        actionLogEl.insertBefore(entry, actionLogEl.firstChild);
        
        // Limit log size
        while (actionLogEl.children.length > 50) {
            actionLogEl.removeChild(actionLogEl.lastChild);
        }
    }

    function setMode(mode) {
        currentMode = mode;
        replayPlayerEl.style.display = mode === 'replay' ? 'block' : 'none';
    }

    // Load replay list
    async function loadReplayList() {
        try {
            const response = await fetch('/api/replays');
            const data = await response.json();
            
            if (data.success && data.replays.length > 0) {
                replayListEl.innerHTML = data.replays.map(id => `
                    <div class="replay-item" data-id="${id}">${id}</div>
                `).join('');
            } else {
                replayListEl.innerHTML = '<p style="color: #888; font-size: 0.9rem;">No replays found</p>';
            }
        } catch (e) {
            console.error('Failed to load replay list:', e);
        }
    }

    // Load specific replay
    async function loadReplay(replayId) {
        try {
            addLog(`Loading replay: ${replayId}`, 'info');
            
            // First, try to download if not available
            await fetch(`/api/replays/${replayId}/download`, { method: 'POST' });
            
            // Then fetch the replay data
            const response = await fetch(`/api/replays/${replayId}`);
            const data = await response.json();
            
            if (data.success && data.replay) {
                replayPlayer.loadReplay(data.replay);
                setMode('replay');
                addLog(`Loaded replay: ${replayId}`, 'info');
            } else {
                addLog(`Failed to load replay: ${data.error || 'Unknown error'}`, 'error');
            }
        } catch (e) {
            addLog(`Failed to load replay: ${e.message}`, 'error');
        }
    }

    // Event listeners
    document.getElementById('load-replay-btn').addEventListener('click', () => {
        const input = document.getElementById('replay-input');
        if (input.value.trim()) {
            loadReplay(input.value.trim());
        }
    });

    document.getElementById('replay-input').addEventListener('keypress', (e) => {
        if (e.key === 'Enter') {
            const input = document.getElementById('replay-input');
            if (input.value.trim()) {
                loadReplay(input.value.trim());
            }
        }
    });

    replayListEl.addEventListener('click', (e) => {
        if (e.target.classList.contains('replay-item')) {
            loadReplay(e.target.dataset.id);
        }
    });

    document.getElementById('play-pause-btn').addEventListener('click', () => {
        const playing = replayPlayer.togglePlayPause();
        document.getElementById('play-pause-btn').textContent = playing ? '⏸ Pause' : '▶ Play';
    });

    document.getElementById('step-back-btn').addEventListener('click', () => {
        replayPlayer.stepBackward();
    });

    document.getElementById('step-forward-btn').addEventListener('click', () => {
        replayPlayer.stepForward();
    });

    const replaySlider = document.getElementById('replay-slider');
    replaySlider.addEventListener('input', () => {
        replayPlayer.goToTurn(parseInt(replaySlider.value));
    });

    replayPlayer.onTurnChange = (current, total) => {
        document.getElementById('replay-turn').textContent = `Turn: ${current}/${total}`;
        replaySlider.max = total;
        replaySlider.value = current;
    };

    // Canvas mouse events for tile info
    canvas.addEventListener('mousemove', (e) => {
        const tileIndex = renderer.getTileAt(e.clientX, e.clientY);
        if (tileIndex !== null && renderer.gameState) {
            const tile = renderer.gameState.map.tiles[tileIndex];
            if (tile) {
                canvas.title = `Tile ${tileIndex}: Army=${tile.army}, Owner=${tile.owner}, ${tile.terrain}`;
            }
        }
    });

    // Initialize
    renderer.renderEmpty();
    ws.connect();
    loadReplayList();

    // Heartbeat
    setInterval(() => {
        if (ws.ws && ws.ws.readyState === WebSocket.OPEN) {
            ws.ping();
        }
    }, 30000);

    // Back to live button
    const liveButton = document.createElement('button');
    liveButton.textContent = '📡 Back to Live';
    liveButton.style.marginTop = '10px';
    liveButton.style.width = '100%';
    liveButton.addEventListener('click', () => {
        setMode('live');
        ws.requestState();
    });
    replayPlayerEl.appendChild(liveButton);

    console.log('GrandMarshal UI initialized');
});
