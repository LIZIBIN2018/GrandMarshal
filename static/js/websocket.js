/**
 * WebSocket connection manager
 */
class GameWebSocket {
    constructor(url) {
        this.url = url || `ws://${window.location.host}/ws`;
        this.ws = null;
        this.reconnectAttempts = 0;
        this.maxReconnectAttempts = 5;
        this.reconnectDelay = 2000;
        this.handlers = {
            onConnect: () => {},
            onDisconnect: () => {},
            onGameState: () => {},
            onGameStarted: () => {},
            onGameEnded: () => {},
            onActionTaken: () => {},
            onBotStateChanged: () => {},
            onError: () => {},
        };
    }

    connect() {
        try {
            this.ws = new WebSocket(this.url);
            
            this.ws.onopen = () => {
                console.log('WebSocket connected');
                this.reconnectAttempts = 0;
                this.handlers.onConnect();
                this.send({ type: 'subscribe' });
            };

            this.ws.onclose = () => {
                console.log('WebSocket disconnected');
                this.handlers.onDisconnect();
                this.attemptReconnect();
            };

            this.ws.onerror = (error) => {
                console.error('WebSocket error:', error);
                this.handlers.onError('Connection error');
            };

            this.ws.onmessage = (event) => {
                try {
                    const message = JSON.parse(event.data);
                    this.handleMessage(message);
                } catch (e) {
                    console.error('Failed to parse message:', e);
                }
            };
        } catch (e) {
            console.error('Failed to connect:', e);
            this.attemptReconnect();
        }
    }

    handleMessage(message) {
        switch (message.type) {
            case 'game_state':
                this.handlers.onGameState(message.state);
                break;
            case 'game_started':
                this.handlers.onGameStarted(message);
                break;
            case 'game_ended':
                this.handlers.onGameEnded(message);
                break;
            case 'action_taken':
                this.handlers.onActionTaken(message);
                break;
            case 'bot_state_changed':
                this.handlers.onBotStateChanged(message.state);
                break;
            case 'error':
                this.handlers.onError(message.message);
                break;
            case 'pong':
                // Heartbeat response
                break;
            default:
                console.log('Unknown message type:', message.type);
        }
    }

    send(message) {
        if (this.ws && this.ws.readyState === WebSocket.OPEN) {
            this.ws.send(JSON.stringify(message));
        }
    }

    requestState() {
        this.send({ type: 'get_state' });
    }

    ping() {
        this.send({ type: 'ping' });
    }

    attemptReconnect() {
        if (this.reconnectAttempts < this.maxReconnectAttempts) {
            this.reconnectAttempts++;
            console.log(`Reconnecting... (${this.reconnectAttempts}/${this.maxReconnectAttempts})`);
            setTimeout(() => this.connect(), this.reconnectDelay);
        }
    }

    disconnect() {
        if (this.ws) {
            this.ws.close();
        }
    }
}

// Export for use in other modules
window.GameWebSocket = GameWebSocket;
