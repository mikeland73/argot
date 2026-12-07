def render_line(p):
    return {"sku": p.line.sku, "qty": p.line.qty, "line_cents": p.line_cents}

def render_order(po):
    return {"id": po.order.order_id, "total_cents": po.total_cents,
            "lines": [render_line(p) for p in po.priced_lines]}

def render_response(priced_orders):
    return {"orders": [render_order(po) for po in priced_orders],
            "grand_total_cents": sum(po.total_cents for po in priced_orders)}
