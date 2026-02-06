/**
 * Replay player for viewing game replays
 */
class ReplayPlayer {
    constructor(renderer) {
        this.renderer = renderer;
        this.replay = null;
        this.currentTurn = 0;
        this.playing = false;
        this.playbackSpeed = 500; // ms per turn
        this.playbackInterval = null;
        this.gameStates = [];
        
        this.onTurnChange = () => {};
    }

    loadReplay(replayData) {
        this.replay = replayData;
        this.currentTurn = 0;
        this.playing = false;
        this.gameStates = this.reconstructStates();
        
        if (this.playbackInterval) {
            clearInterval(this.playbackInterval);
            this.playbackInterval = null;
        }
        
        this.goToTurn(0);
    }

    reconstructStates() {
        if (!this.replay) return [];
        
        const states = [];
        const { initial_map, moves, width, height, total_turns } = this.replay;
        
        // Initialize map
        let currentMap = this.createInitialMap(initial_map);
        states.push(this.cloneMap(currentMap));
        
        // Apply moves turn by turn
        let moveIndex = 0;
        for (let turn = 1; turn <= total_turns; turn++) {
            // Apply army growth
            this.applyArmyGrowth(currentMap, turn);
            
            // Apply moves for this turn
            while (moveIndex < moves.length && moves[moveIndex].turn === turn) {
                this.applyMove(currentMap, moves[moveIndex]);
                moveIndex++;
            }
            
            states.push(this.cloneMap(currentMap));
        }
        
        return states;
    }

    createInitialMap(mapData) {
        const { width, height, terrain, armies, cities, generals, mountains } = mapData;
        const tiles = [];
        
        for (let i = 0; i < width * height; i++) {
            const isMountain = mountains.includes(i);
            const isCity = cities.includes(i);
            const generalOwner = generals.findIndex(g => g === i);
            
            tiles.push({
                terrain: isMountain ? 'Mountain' : (isCity ? 'City' : 'Empty'),
                army: armies[i] || 0,
                owner: generalOwner >= 0 ? generalOwner : (terrain[i] >= 0 ? terrain[i] : -1),
                visible: true,
                is_city: isCity,
                is_general: generalOwner >= 0,
            });
        }
        
        return { width, height, tiles, cities, generals };
    }

    cloneMap(map) {
        return {
            width: map.width,
            height: map.height,
            tiles: map.tiles.map(t => ({ ...t })),
            cities: [...map.cities],
            generals: [...map.generals],
        };
    }

    applyArmyGrowth(map, turn) {
        for (const tile of map.tiles) {
            if (tile.owner >= 0) {
                // Cities and generals get +1 every turn
                if (tile.is_city || tile.is_general) {
                    tile.army += 1;
                }
                // All tiles get +1 every 50 turns
                if (turn % 50 === 0) {
                    tile.army += 1;
                }
            }
        }
    }

    applyMove(map, move) {
        const { player, from, to, is_half } = move;
        const fromTile = map.tiles[from];
        const toTile = map.tiles[to];
        
        if (!fromTile || !toTile) return;
        
        const moveArmy = is_half ? Math.floor(fromTile.army / 2) : fromTile.army - 1;
        fromTile.army -= moveArmy;
        
        if (toTile.owner === player) {
            // Moving to own tile
            toTile.army += moveArmy;
        } else if (toTile.owner < 0) {
            // Capturing neutral
            if (moveArmy > toTile.army) {
                toTile.army = moveArmy - toTile.army;
                toTile.owner = player;
            } else {
                toTile.army -= moveArmy;
            }
        } else {
            // Attacking enemy
            if (moveArmy > toTile.army) {
                const wasGeneral = toTile.is_general;
                toTile.army = moveArmy - toTile.army;
                toTile.owner = player;
                
                // Convert captured general to city
                if (wasGeneral) {
                    toTile.is_general = false;
                    toTile.is_city = true;
                    toTile.terrain = 'City';
                }
            } else {
                toTile.army -= moveArmy;
            }
        }
    }

    goToTurn(turn) {
        if (!this.gameStates.length) return;
        
        this.currentTurn = Math.max(0, Math.min(turn, this.gameStates.length - 1));
        
        const state = this.gameStates[this.currentTurn];
        this.renderer.setGameState({ map: state, turn: this.currentTurn });
        
        this.onTurnChange(this.currentTurn, this.gameStates.length - 1);
    }

    play() {
        if (!this.replay || this.playing) return;
        
        this.playing = true;
        this.playbackInterval = setInterval(() => {
            if (this.currentTurn < this.gameStates.length - 1) {
                this.goToTurn(this.currentTurn + 1);
            } else {
                this.pause();
            }
        }, this.playbackSpeed);
    }

    pause() {
        this.playing = false;
        if (this.playbackInterval) {
            clearInterval(this.playbackInterval);
            this.playbackInterval = null;
        }
    }

    togglePlayPause() {
        if (this.playing) {
            this.pause();
        } else {
            this.play();
        }
        return this.playing;
    }

    stepForward() {
        this.pause();
        this.goToTurn(this.currentTurn + 1);
    }

    stepBackward() {
        this.pause();
        this.goToTurn(this.currentTurn - 1);
    }

    setSpeed(speed) {
        this.playbackSpeed = speed;
        if (this.playing) {
            this.pause();
            this.play();
        }
    }

    getTotalTurns() {
        return this.gameStates.length - 1;
    }

    isPlaying() {
        return this.playing;
    }
}

// Export for use in other modules
window.ReplayPlayer = ReplayPlayer;
