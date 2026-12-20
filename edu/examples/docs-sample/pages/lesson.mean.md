# lesson.mean

## Signature
```python
mean(values) -> float
```

## Brief
Arithmetic mean of a non-empty list.

## Description
Adds the values and divides by how many there are: $\bar{x} = \frac{1}{n}\sum_{i=1}^{n} x_i$.

## Parameters
| Name | Description |
|------|-------------|
| `values` | A non-empty list of numbers. |

## Returns
The mean, as a float.

## Notes
An empty list raises `ZeroDivisionError`.

## Examples
```python
## the mean of three numbers
mean([1, 2, 3])  # 2.0
```

## See also
[Stats.mean](edu:lesson.Stats.mean), [median](edu:lesson.median)
