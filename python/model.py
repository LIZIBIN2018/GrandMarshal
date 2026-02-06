"""
Neural network model for generals.io AI

Architecture:
- CNN for spatial feature extraction from map
- MLP head for action probability output
"""

import torch
import torch.nn as nn
import torch.nn.functional as F


class ConvBlock(nn.Module):
    """Convolutional block with batch norm and ReLU"""
    
    def __init__(self, in_channels, out_channels, kernel_size=3, padding=1):
        super().__init__()
        self.conv = nn.Conv2d(in_channels, out_channels, kernel_size, padding=padding)
        self.bn = nn.BatchNorm2d(out_channels)
        
    def forward(self, x):
        return F.relu(self.bn(self.conv(x)))


class ResBlock(nn.Module):
    """Residual block"""
    
    def __init__(self, channels):
        super().__init__()
        self.conv1 = nn.Conv2d(channels, channels, 3, padding=1)
        self.bn1 = nn.BatchNorm2d(channels)
        self.conv2 = nn.Conv2d(channels, channels, 3, padding=1)
        self.bn2 = nn.BatchNorm2d(channels)
        
    def forward(self, x):
        residual = x
        x = F.relu(self.bn1(self.conv1(x)))
        x = self.bn2(self.conv2(x))
        return F.relu(x + residual)


class GeneralsNet(nn.Module):
    """
    Neural network for generals.io
    
    Input: (batch, channels, height, width) - game state tensor
    Output: (batch, num_actions) - action probabilities
    
    State channels (6):
        0: Terrain (normalized)
        1: Army count (log-normalized)
        2: Ownership (1=ours, -1=enemy, 0=neutral)
        3: Is city
        4: Is general
        5: Visibility
    
    Action space:
        Each tile can move in 4 directions with full or half army
        Total actions = width * height * 4 * 2
    """
    
    def __init__(self, 
                 input_channels=6,
                 hidden_channels=64,
                 num_res_blocks=4,
                 max_map_size=25):
        super().__init__()
        
        self.max_map_size = max_map_size
        self.hidden_channels = hidden_channels
        
        # Initial convolution
        self.input_conv = ConvBlock(input_channels, hidden_channels)
        
        # Residual blocks
        self.res_blocks = nn.ModuleList([
            ResBlock(hidden_channels) for _ in range(num_res_blocks)
        ])
        
        # Policy head (action probabilities)
        self.policy_conv = ConvBlock(hidden_channels, 32, kernel_size=1, padding=0)
        self.policy_fc = nn.Linear(32 * max_map_size * max_map_size, 
                                   max_map_size * max_map_size * 8)
        
        # Value head (game outcome prediction)
        self.value_conv = ConvBlock(hidden_channels, 16, kernel_size=1, padding=0)
        self.value_fc1 = nn.Linear(16 * max_map_size * max_map_size, 256)
        self.value_fc2 = nn.Linear(256, 1)
        
    def forward(self, x, return_value=False):
        """
        Forward pass
        
        Args:
            x: (batch, channels, height, width) input tensor
            return_value: whether to also return value estimate
            
        Returns:
            policy: (batch, num_actions) action log-probabilities
            value: (batch, 1) value estimate (if return_value=True)
        """
        batch_size = x.size(0)
        h, w = x.size(2), x.size(3)
        
        # Pad to max_map_size if needed
        if h < self.max_map_size or w < self.max_map_size:
            pad_h = self.max_map_size - h
            pad_w = self.max_map_size - w
            x = F.pad(x, (0, pad_w, 0, pad_h), mode='constant', value=0)
        
        # Feature extraction
        x = self.input_conv(x)
        for block in self.res_blocks:
            x = block(x)
        
        # Policy head
        policy = self.policy_conv(x)
        policy = policy.view(batch_size, -1)
        policy = self.policy_fc(policy)
        
        # Mask invalid actions (actions outside actual map)
        if h < self.max_map_size or w < self.max_map_size:
            mask = self._create_action_mask(h, w, batch_size, x.device)
            policy = policy.masked_fill(~mask, float('-inf'))
        
        policy = F.log_softmax(policy, dim=-1)
        
        if return_value:
            # Value head
            value = self.value_conv(x)
            value = value.view(batch_size, -1)
            value = F.relu(self.value_fc1(value))
            value = torch.tanh(self.value_fc2(value))
            return policy, value
        
        return policy
    
    def _create_action_mask(self, h, w, batch_size, device):
        """Create mask for valid actions"""
        mask = torch.zeros(batch_size, self.max_map_size * self.max_map_size * 8, 
                          dtype=torch.bool, device=device)
        
        for y in range(h):
            for x in range(w):
                idx = y * self.max_map_size + x
                for d in range(4):
                    for half in range(2):
                        action_idx = idx * 8 + d * 2 + half
                        # Check if move is within bounds
                        valid = True
                        if d == 0 and y == 0:  # Up
                            valid = False
                        elif d == 1 and y == h - 1:  # Down
                            valid = False
                        elif d == 2 and x == 0:  # Left
                            valid = False
                        elif d == 3 and x == w - 1:  # Right
                            valid = False
                        
                        if valid and action_idx < mask.size(1):
                            mask[:, action_idx] = True
        
        return mask
    
    def get_action(self, state, temperature=1.0):
        """
        Sample an action from the policy
        
        Args:
            state: (channels, height, width) state tensor
            temperature: sampling temperature (0 = greedy)
            
        Returns:
            action: (from_idx, to_idx, is_half) tuple
        """
        self.eval()
        with torch.no_grad():
            state = state.unsqueeze(0)  # Add batch dimension
            policy = self(state)
            
            if temperature == 0:
                action_idx = policy.argmax(dim=-1).item()
            else:
                probs = F.softmax(policy / temperature, dim=-1)
                action_idx = torch.multinomial(probs, 1).item()
            
            return self._decode_action(action_idx, state.size(3))
    
    def _decode_action(self, action_idx, width):
        """Decode action index to (from, to, is_half)"""
        tile_idx = action_idx // 8
        remainder = action_idx % 8
        direction = remainder // 2
        is_half = remainder % 2 == 1
        
        x = tile_idx % width
        y = tile_idx // width
        
        # Calculate destination
        if direction == 0:  # Up
            to_idx = (y - 1) * width + x
        elif direction == 1:  # Down
            to_idx = (y + 1) * width + x
        elif direction == 2:  # Left
            to_idx = y * width + (x - 1)
        else:  # Right
            to_idx = y * width + (x + 1)
        
        return tile_idx, to_idx, is_half


class GeneralsNetSmall(GeneralsNet):
    """Smaller version for faster training"""
    
    def __init__(self, max_map_size=25):
        super().__init__(
            input_channels=6,
            hidden_channels=32,
            num_res_blocks=2,
            max_map_size=max_map_size
        )


if __name__ == "__main__":
    # Test the model
    model = GeneralsNet()
    
    # Dummy input (batch=2, channels=6, height=20, width=20)
    x = torch.randn(2, 6, 20, 20)
    
    policy = model(x)
    print(f"Policy shape: {policy.shape}")  # (2, 5000)
    
    policy, value = model(x, return_value=True)
    print(f"Value shape: {value.shape}")  # (2, 1)
    
    # Test action sampling
    state = torch.randn(6, 15, 15)
    action = model.get_action(state, temperature=1.0)
    print(f"Sampled action: {action}")
