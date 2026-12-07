from model import BadOrder

def render_line(p):
    return {"sku": p.line.sku, "qty": p.line.qty, "line_cents": p.line_cents,
            "discount_pct": p.line.discount_pct}

def render_order(po):
    if isinstance(po, BadOrder):
        return {"id": po.order_id, "error": po.reason}
    return {"id": po.order.order_id, "total_cents": po.total_cents,
            "lines": [render_line(p) for p in po.priced_lines]}

def render_response(priced_orders):
    return {"orders": [render_order(po) for po in priced_orders],
            "grand_total_cents": sum(po.total_cents for po in priced_orders
                                     if not isinstance(po, BadOrder))}
