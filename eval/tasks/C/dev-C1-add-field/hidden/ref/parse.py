from model import Line, Order, BadOrder

class BadDiscount(Exception):
    pass

def parse_line(raw):
    d = raw.get("discount_pct", 0)
    if isinstance(d, bool) or not isinstance(d, int) or d < 0 or d > 100:
        raise BadDiscount()
    return Line(raw["sku"], raw["qty"], raw["unit_cents"], d)

def parse_order(raw):
    try:
        return Order(raw["id"], [parse_line(x) for x in raw["lines"]])
    except BadDiscount:
        return BadOrder(raw["id"], "bad_discount")

def parse_request(doc):
    return [parse_order(o) for o in doc["orders"]]
