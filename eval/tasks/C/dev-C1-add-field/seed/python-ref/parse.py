from model import Line, Order

def parse_line(raw):
    return Line(raw["sku"], raw["qty"], raw["unit_cents"])

def parse_order(raw):
    return Order(raw["id"], [parse_line(x) for x in raw["lines"]])

def parse_request(doc):
    return [parse_order(o) for o in doc["orders"]]
