This field note explains why a fixed memory budget still allows a
practical training batch. It records the assumptions behind the
implementation without claiming a benchmark result.

# Gradient Accumulation in Practice

Gradient accumulation splits a large logical batch into smaller
micro-batches. Each micro-batch contributes one forward and backward
pass, and the optimizer steps once after enough micro-batches have
been accumulated.

## Why It Fits in Memory

The activations of a single micro-batch dominate the peak memory.
Larger micro-batches improve hardware utilisation, while smaller ones
leave room for the optimizer state and temporary buffers.

# Memory Budget

For a model with $P$ parameters and $B$ tokens per micro-batch, the
activation budget grows roughly linearly with $B$. The update rule is

$$\theta_{t+1} = \theta_t - \eta g_t$$

where $g_t$ is the accumulated gradient after $K$ micro-batches.

| Micro-batches | Tokens per step | Peak memory |
| --- | ---: | ---: |
| 1 | 1024 | 14.2 GiB |
| 4 | 4096 | 15.1 GiB |
| 8 | 8192 | 16.0 GiB |

The memory column includes weights, gradients, optimizer state and
activations at the end of each micro-batch.

# Implementation Notes

The accumulation loop keeps a single `grad_accum` buffer in device
memory. A minimal sketch is shown below.

```rust
for micro in batch.chunks(micro_batch_size) {
    let loss: f32 = model.forward(micro).sum();
    loss.backward();
}
```

- Divide the logical batch evenly across micro-batches.
- Scale the loss by `1.0 / micro_batches` before calling `backward`.
- Reset the gradient buffer only after the optimizer step.
