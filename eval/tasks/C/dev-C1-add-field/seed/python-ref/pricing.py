from model import PricedLine, PricedOrder

def price_line(line):
    return PricedLine(line, line.qty * line.unit_cents)

def price_order(order):
    priced = [price_line(x) for x in order.lines]
    return PricedOrder(order, priced, sum(p.line_cents for p in priced))
