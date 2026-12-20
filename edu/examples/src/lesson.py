"""Sample lesson file for the DeckCraft Edu showcase deck (file-backed code blocks)."""


#region mean
def mean(values):
    """Arithmetic mean of a non-empty list."""
    return sum(values) / len(values)
#endregion


class Stats:
    """Running statistics."""

    def __init__(self):
        self.n = 0
        self.total = 0.0

    def add(self, x):
        self.n += 1
        self.total += x

    def mean(self):
        return self.total / self.n


if __name__ == "__main__":
    print(mean([1, 2, 3]))
