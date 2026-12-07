class Line:
    def __init__(self, sku, qty, unit_cents, discount_pct):
        self.discount_pct = discount_pct
        self.sku = sku
        self.qty = qty
        self.unit_cents = unit_cents

class Order:
    def __init__(self, order_id, lines):
        self.order_id = order_id
        self.lines = lines

class PricedLine:
    def __init__(self, line, line_cents):
        self.line = line
        self.line_cents = line_cents

class PricedOrder:
    def __init__(self, order, priced_lines, total_cents):
        self.order = order
        self.priced_lines = priced_lines
        self.total_cents = total_cents

class BadOrder:
    def __init__(self, order_id, reason):
        self.order_id = order_id
        self.reason = reason
