from model import PricedLine, PricedOrder, BadOrder

def price_line(line):
    return PricedLine(line, line.qty * line.unit_cents * (100 - line.discount_pct) // 100)

def price_order(order):
    if isinstance(order, BadOrder):
        return order
    priced = [price_line(x) for x in order.lines]
    return PricedOrder(order, priced, sum(p.line_cents for p in priced))
