"""
Export trained PyTorch model to ONNX format for Rust inference
"""

import argparse
import torch
import torch.onnx
import onnx
import onnxruntime as ort
import numpy as np

from model import GeneralsNet, GeneralsNetSmall


def export_to_onnx(checkpoint_path, output_path, small=False, max_map_size=25):
    """Export PyTorch model to ONNX"""
    
    # Load model
    if small:
        model = GeneralsNetSmall(max_map_size=max_map_size)
    else:
        model = GeneralsNet(max_map_size=max_map_size)
    
    checkpoint = torch.load(checkpoint_path, map_location='cpu')
    model.load_state_dict(checkpoint['model_state_dict'])
    model.eval()
    
    print(f"Loaded model from {checkpoint_path}")
    print(f"Validation accuracy: {checkpoint.get('val_acc', 'N/A')}")
    
    # Create dummy input
    dummy_input = torch.randn(1, 6, max_map_size, max_map_size)
    
    # Export to ONNX
    print(f"Exporting to {output_path}...")
    
    torch.onnx.export(
        model,
        dummy_input,
        output_path,
        export_params=True,
        opset_version=14,
        do_constant_folding=True,
        input_names=['state'],
        output_names=['action_probs'],
        dynamic_axes={
            'state': {0: 'batch_size'},
            'action_probs': {0: 'batch_size'}
        }
    )
    
    # Verify the exported model
    print("Verifying exported model...")
    onnx_model = onnx.load(output_path)
    onnx.checker.check_model(onnx_model)
    
    # Test with ONNX Runtime
    print("Testing with ONNX Runtime...")
    ort_session = ort.InferenceSession(output_path)
    
    # Run inference
    ort_inputs = {'state': dummy_input.numpy()}
    ort_outputs = ort_session.run(None, ort_inputs)
    
    # Compare outputs
    with torch.no_grad():
        torch_output = model(dummy_input).numpy()
    
    np.testing.assert_allclose(torch_output, ort_outputs[0], rtol=1e-3, atol=1e-5)
    
    print("ONNX export successful!")
    print(f"Output shape: {ort_outputs[0].shape}")
    print(f"Model saved to: {output_path}")
    
    # Print model info
    print("\nModel Info:")
    print(f"  Input: state [{1}, 6, {max_map_size}, {max_map_size}]")
    print(f"  Output: action_probs [{1}, {max_map_size * max_map_size * 8}]")
    

def main():
    parser = argparse.ArgumentParser(description='Export model to ONNX')
    parser.add_argument('--checkpoint', type=str, default='../models/best_model.pt',
                       help='Path to PyTorch checkpoint')
    parser.add_argument('--output', type=str, default='../models/model.onnx',
                       help='Output ONNX file path')
    parser.add_argument('--small', action='store_true',
                       help='Use small model architecture')
    parser.add_argument('--max-map-size', type=int, default=25,
                       help='Maximum map size')
    args = parser.parse_args()
    
    export_to_onnx(args.checkpoint, args.output, args.small, args.max_map_size)


if __name__ == '__main__':
    main()
