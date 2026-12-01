# Level 2 & 3 Dynamic HTTP Web Application in RustyPy
# Native LLVM Router matching path_id -> developer handler logic

def router_handler(path_id):
    print(path_id)
    if path_id == 1:
        return 200
    if path_id == 2:
        return 200
    return 404

port = 8080
print(port)
serve(port, router_handler)
