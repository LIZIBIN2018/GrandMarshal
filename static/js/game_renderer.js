/**
 * Game renderer using HTML5 Canvas
 */
class GameRenderer {
    constructor(canvas) {
        this.canvas = canvas;
        this.ctx = canvas.getContext('2d');
        this.tileSize = 30;
        this.padding = 2;
        this.gameState = null;
        this.playerColors = [
            '#e94560', // Red (player 0)
            '#3498db', // Blue
            '#2ecc71', // Green
            '#f39c12', // Orange
            '#9b59b6', // Purple
            '#1abc9c', // Teal
            '#e74c3c', // Crimson
            '#34495e', // Dark gray
        ];
        this.highlightedTile = null;
    }

    setGameState(state) {
        this.gameState = state;
        if (state && state.map) {
            this.resizeCanvas(state.map.width, state.map.height);
        }
        this.render();
    }

    resizeCanvas(width, height) {
        const totalWidth = width * (this.tileSize + this.padding) + this.padding;
        const totalHeight = height * (this.tileSize + this.padding) + this.padding;
        this.canvas.width = totalWidth;
        this.canvas.height = totalHeight;
    }

    render() {
        if (!this.gameState || !this.gameState.map) {
            this.renderEmpty();
            return;
        }

        const map = this.gameState.map;
        const { width, height, tiles } = map;

        // Clear canvas
        this.ctx.fillStyle = '#0f0f23';
        this.ctx.fillRect(0, 0, this.canvas.width, this.canvas.height);

        // Render each tile
        for (let y = 0; y < height; y++) {
            for (let x = 0; x < width; x++) {
                const index = y * width + x;
                const tile = tiles[index];
                this.renderTile(x, y, tile, index);
            }
        }

        // Render highlight
        if (this.highlightedTile !== null) {
            this.renderHighlight(this.highlightedTile);
        }
    }

    renderTile(x, y, tile, index) {
        const px = this.padding + x * (this.tileSize + this.padding);
        const py = this.padding + y * (this.tileSize + this.padding);

        // Background color based on terrain and ownership
        let bgColor = this.getTileColor(tile);
        
        this.ctx.fillStyle = bgColor;
        this.ctx.fillRect(px, py, this.tileSize, this.tileSize);

        // Border for special tiles
        if (tile.is_city || tile.is_general) {
            this.ctx.strokeStyle = tile.is_general ? '#f9d423' : '#888';
            this.ctx.lineWidth = 2;
            this.ctx.strokeRect(px + 1, py + 1, this.tileSize - 2, this.tileSize - 2);
        }

        // Army count
        if (tile.visible && tile.army > 0) {
            this.renderArmyCount(px, py, tile.army, tile.owner);
        }

        // Icons for special terrain
        if (tile.terrain === 'Mountain') {
            this.renderMountainIcon(px, py);
        } else if (tile.terrain === 'City' && tile.owner < 0) {
            this.renderCityIcon(px, py);
        } else if (tile.is_general) {
            this.renderGeneralIcon(px, py, tile.owner);
        }
    }

    getTileColor(tile) {
        if (!tile.visible) {
            return tile.terrain === 'FogObstacle' ? '#1a1a2e' : '#0a0a15';
        }

        switch (tile.terrain) {
            case 'Mountain':
                return '#2c2c2c';
            case 'Swamp':
                return '#1a3a2a';
            default:
                if (tile.owner >= 0 && tile.owner < this.playerColors.length) {
                    return this.adjustBrightness(this.playerColors[tile.owner], -30);
                }
                return tile.is_city ? '#3a3a4a' : '#1a1a2e';
        }
    }

    renderArmyCount(px, py, army, owner) {
        this.ctx.fillStyle = owner >= 0 ? '#fff' : '#888';
        this.ctx.font = army > 99 ? '10px Arial' : '12px Arial';
        this.ctx.textAlign = 'center';
        this.ctx.textBaseline = 'middle';
        this.ctx.fillText(
            army.toString(),
            px + this.tileSize / 2,
            py + this.tileSize / 2
        );
    }

    renderMountainIcon(px, py) {
        this.ctx.fillStyle = '#555';
        this.ctx.beginPath();
        this.ctx.moveTo(px + this.tileSize / 2, py + 5);
        this.ctx.lineTo(px + this.tileSize - 5, py + this.tileSize - 5);
        this.ctx.lineTo(px + 5, py + this.tileSize - 5);
        this.ctx.closePath();
        this.ctx.fill();
    }

    renderCityIcon(px, py) {
        this.ctx.fillStyle = '#666';
        const cx = px + this.tileSize / 2;
        const cy = py + this.tileSize / 2;
        this.ctx.fillRect(cx - 6, cy - 4, 12, 10);
        this.ctx.fillRect(cx - 3, cy - 8, 6, 4);
    }

    renderGeneralIcon(px, py, owner) {
        this.ctx.fillStyle = '#f9d423';
        const cx = px + this.tileSize / 2;
        const cy = py + this.tileSize / 2 - 2;
        
        // Crown shape
        this.ctx.beginPath();
        this.ctx.moveTo(cx - 8, cy + 6);
        this.ctx.lineTo(cx - 8, cy - 2);
        this.ctx.lineTo(cx - 4, cy + 2);
        this.ctx.lineTo(cx, cy - 4);
        this.ctx.lineTo(cx + 4, cy + 2);
        this.ctx.lineTo(cx + 8, cy - 2);
        this.ctx.lineTo(cx + 8, cy + 6);
        this.ctx.closePath();
        this.ctx.fill();
    }

    renderHighlight(index) {
        if (!this.gameState || !this.gameState.map) return;
        
        const { width } = this.gameState.map;
        const x = index % width;
        const y = Math.floor(index / width);
        const px = this.padding + x * (this.tileSize + this.padding);
        const py = this.padding + y * (this.tileSize + this.padding);

        this.ctx.strokeStyle = '#f9d423';
        this.ctx.lineWidth = 3;
        this.ctx.strokeRect(px - 1, py - 1, this.tileSize + 2, this.tileSize + 2);
    }

    renderEmpty() {
        this.ctx.fillStyle = '#0f0f23';
        this.ctx.fillRect(0, 0, this.canvas.width, this.canvas.height);
        
        this.ctx.fillStyle = '#444';
        this.ctx.font = '20px Arial';
        this.ctx.textAlign = 'center';
        this.ctx.textBaseline = 'middle';
        this.ctx.fillText(
            'Waiting for game...',
            this.canvas.width / 2,
            this.canvas.height / 2
        );
    }

    highlightAction(from, to) {
        // Animate action
        this.highlightedTile = from;
        this.render();
        
        setTimeout(() => {
            this.highlightedTile = to;
            this.render();
        }, 150);

        setTimeout(() => {
            this.highlightedTile = null;
            this.render();
        }, 300);
    }

    adjustBrightness(hex, amount) {
        const num = parseInt(hex.replace('#', ''), 16);
        const r = Math.min(255, Math.max(0, (num >> 16) + amount));
        const g = Math.min(255, Math.max(0, ((num >> 8) & 0x00FF) + amount));
        const b = Math.min(255, Math.max(0, (num & 0x0000FF) + amount));
        return `#${((r << 16) | (g << 8) | b).toString(16).padStart(6, '0')}`;
    }

    getTileAt(mouseX, mouseY) {
        if (!this.gameState || !this.gameState.map) return null;
        
        const rect = this.canvas.getBoundingClientRect();
        const x = mouseX - rect.left;
        const y = mouseY - rect.top;
        
        const tileX = Math.floor((x - this.padding) / (this.tileSize + this.padding));
        const tileY = Math.floor((y - this.padding) / (this.tileSize + this.padding));
        
        const { width, height } = this.gameState.map;
        if (tileX >= 0 && tileX < width && tileY >= 0 && tileY < height) {
            return tileY * width + tileX;
        }
        return null;
    }
}

// Export for use in other modules
window.GameRenderer = GameRenderer;
