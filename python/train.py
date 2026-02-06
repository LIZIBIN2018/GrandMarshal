"""
Training script for generals.io AI model

Uses imitation learning (behavioral cloning) from replay data,
with optional reinforcement learning fine-tuning.
"""

import json
import argparse
import os
from pathlib import Path
from datetime import datetime

import torch
import torch.nn as nn
import torch.optim as optim
from torch.utils.data import Dataset, DataLoader
from torch.utils.tensorboard import SummaryWriter
from tqdm import tqdm
import numpy as np

from model import GeneralsNet, GeneralsNetSmall


class ReplayDataset(Dataset):
    """Dataset for loading training samples from replay data"""
    
    def __init__(self, data_path, max_map_size=25):
        self.max_map_size = max_map_size
        self.samples = []
        
        # Load data
        print(f"Loading training data from {data_path}...")
        with open(data_path, 'r') as f:
            data = json.load(f)
        
        # Process samples
        for i, (state, action, outcome, width, height) in enumerate(zip(
            data['states'], 
            data['actions'],
            data['outcomes'],
            data['widths'],
            data['heights']
        )):
            # Skip samples without actions (observation only)
            if action is None:
                continue
                
            # Convert state to tensor
            state_tensor = self._process_state(state, width, height)
            
            # Convert action to index
            action_idx = self._encode_action(action, width)
            
            self.samples.append({
                'state': state_tensor,
                'action': action_idx,
                'outcome': outcome,
                'width': width,
                'height': height,
            })
        
        print(f"Loaded {len(self.samples)} training samples")
    
    def _process_state(self, state_flat, width, height):
        """Convert flat state to tensor (C, H, W)"""
        channels = 6
        size = width * height
        
        # Reshape to (C, H, W)
        state = np.array(state_flat, dtype=np.float32)
        state = state.reshape(channels, height, width)
        
        # Pad to max_map_size
        if height < self.max_map_size or width < self.max_map_size:
            padded = np.zeros((channels, self.max_map_size, self.max_map_size), 
                            dtype=np.float32)
            padded[:, :height, :width] = state
            state = padded
        
        return torch.from_numpy(state)
    
    def _encode_action(self, action, width):
        """Encode action [from, to, is_half] to index"""
        from_idx, to_idx, is_half = action
        
        # Determine direction
        from_x, from_y = from_idx % width, from_idx // width
        to_x, to_y = to_idx % width, to_idx // width
        
        if to_y < from_y:
            direction = 0  # Up
        elif to_y > from_y:
            direction = 1  # Down
        elif to_x < from_x:
            direction = 2  # Left
        else:
            direction = 3  # Right
        
        # Calculate action index in padded space
        padded_from = from_y * self.max_map_size + from_x
        action_idx = padded_from * 8 + direction * 2 + (1 if is_half else 0)
        
        return action_idx
    
    def __len__(self):
        return len(self.samples)
    
    def __getitem__(self, idx):
        sample = self.samples[idx]
        return {
            'state': sample['state'],
            'action': sample['action'],
            'outcome': sample['outcome'],
        }


def train_epoch(model, dataloader, optimizer, criterion, device):
    """Train for one epoch"""
    model.train()
    total_loss = 0
    correct = 0
    total = 0
    
    for batch in tqdm(dataloader, desc="Training"):
        states = batch['state'].to(device)
        actions = batch['action'].to(device)
        
        optimizer.zero_grad()
        
        # Forward pass
        policy = model(states)
        
        # Cross-entropy loss for imitation learning
        loss = criterion(policy, actions)
        
        # Backward pass
        loss.backward()
        optimizer.step()
        
        total_loss += loss.item()
        
        # Calculate accuracy
        _, predicted = policy.max(1)
        correct += (predicted == actions).sum().item()
        total += actions.size(0)
    
    avg_loss = total_loss / len(dataloader)
    accuracy = correct / total
    
    return avg_loss, accuracy


def evaluate(model, dataloader, criterion, device):
    """Evaluate on validation set"""
    model.eval()
    total_loss = 0
    correct = 0
    total = 0
    
    with torch.no_grad():
        for batch in dataloader:
            states = batch['state'].to(device)
            actions = batch['action'].to(device)
            
            policy = model(states)
            loss = criterion(policy, actions)
            
            total_loss += loss.item()
            
            _, predicted = policy.max(1)
            correct += (predicted == actions).sum().item()
            total += actions.size(0)
    
    avg_loss = total_loss / len(dataloader)
    accuracy = correct / total
    
    return avg_loss, accuracy


def main():
    parser = argparse.ArgumentParser(description='Train generals.io AI model')
    parser.add_argument('--data', type=str, default='../data/training/training_data_numpy.json',
                       help='Path to training data')
    parser.add_argument('--output', type=str, default='../models',
                       help='Output directory for models')
    parser.add_argument('--epochs', type=int, default=100,
                       help='Number of training epochs')
    parser.add_argument('--batch-size', type=int, default=64,
                       help='Batch size')
    parser.add_argument('--lr', type=float, default=1e-3,
                       help='Learning rate')
    parser.add_argument('--small', action='store_true',
                       help='Use smaller model')
    parser.add_argument('--max-map-size', type=int, default=25,
                       help='Maximum map size')
    args = parser.parse_args()
    
    # Setup
    device = torch.device('cuda' if torch.cuda.is_available() else 'cpu')
    print(f"Using device: {device}")
    
    os.makedirs(args.output, exist_ok=True)
    
    # Load data
    dataset = ReplayDataset(args.data, max_map_size=args.max_map_size)
    
    # Split train/val
    train_size = int(0.9 * len(dataset))
    val_size = len(dataset) - train_size
    train_dataset, val_dataset = torch.utils.data.random_split(
        dataset, [train_size, val_size]
    )
    
    train_loader = DataLoader(train_dataset, batch_size=args.batch_size, 
                             shuffle=True, num_workers=4)
    val_loader = DataLoader(val_dataset, batch_size=args.batch_size, 
                           shuffle=False, num_workers=4)
    
    # Model
    if args.small:
        model = GeneralsNetSmall(max_map_size=args.max_map_size)
    else:
        model = GeneralsNet(max_map_size=args.max_map_size)
    model = model.to(device)
    
    print(f"Model parameters: {sum(p.numel() for p in model.parameters()):,}")
    
    # Training setup
    criterion = nn.NLLLoss()
    optimizer = optim.Adam(model.parameters(), lr=args.lr)
    scheduler = optim.lr_scheduler.ReduceLROnPlateau(optimizer, patience=5, factor=0.5)
    
    # Tensorboard
    timestamp = datetime.now().strftime('%Y%m%d_%H%M%S')
    writer = SummaryWriter(f'runs/generals_{timestamp}')
    
    # Training loop
    best_val_acc = 0
    
    for epoch in range(args.epochs):
        print(f"\nEpoch {epoch + 1}/{args.epochs}")
        
        # Train
        train_loss, train_acc = train_epoch(model, train_loader, optimizer, 
                                           criterion, device)
        
        # Evaluate
        val_loss, val_acc = evaluate(model, val_loader, criterion, device)
        
        # Learning rate scheduling
        scheduler.step(val_loss)
        
        # Logging
        print(f"Train Loss: {train_loss:.4f}, Train Acc: {train_acc:.4f}")
        print(f"Val Loss: {val_loss:.4f}, Val Acc: {val_acc:.4f}")
        
        writer.add_scalar('Loss/train', train_loss, epoch)
        writer.add_scalar('Loss/val', val_loss, epoch)
        writer.add_scalar('Accuracy/train', train_acc, epoch)
        writer.add_scalar('Accuracy/val', val_acc, epoch)
        writer.add_scalar('LR', optimizer.param_groups[0]['lr'], epoch)
        
        # Save best model
        if val_acc > best_val_acc:
            best_val_acc = val_acc
            torch.save({
                'epoch': epoch,
                'model_state_dict': model.state_dict(),
                'optimizer_state_dict': optimizer.state_dict(),
                'val_acc': val_acc,
            }, os.path.join(args.output, 'best_model.pt'))
            print(f"Saved new best model with val_acc: {val_acc:.4f}")
    
    # Save final model
    torch.save({
        'epoch': args.epochs,
        'model_state_dict': model.state_dict(),
        'optimizer_state_dict': optimizer.state_dict(),
        'val_acc': val_acc,
    }, os.path.join(args.output, 'final_model.pt'))
    
    writer.close()
    print("\nTraining complete!")
    print(f"Best validation accuracy: {best_val_acc:.4f}")


if __name__ == '__main__':
    main()
