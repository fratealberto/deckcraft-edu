# lesson.Stats

## Signature
```python
Stats()
```

## Brief
Running statistics, one value at a time.

## Description
Keeps the count and the total of the values added with [add](edu:lesson.Stats.add), so the
[mean](edu:lesson.Stats.mean) is known without keeping the values.

## Examples
```python
s = Stats()
for x in [1, 2, 3]:
    s.add(x)
s.mean()  # 2.0
```
