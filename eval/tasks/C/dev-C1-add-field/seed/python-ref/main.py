import json, sys
from parse import parse_request
from pricing import price_order
from render import render_response

def main():
    orders = parse_request(json.load(sys.stdin))
    json.dump(render_response([price_order(o) for o in orders]), sys.stdout)

main()
