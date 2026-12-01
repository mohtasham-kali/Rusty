# A struct with two integer fields
struct Point:
    x
    y

# Create a point instance
p = Point { x: 10, y: 25 }

# Access fields and compute
result = p.x + p.y
print(result)
result
