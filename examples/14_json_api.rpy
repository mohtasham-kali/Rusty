# Layer 4 Native JSON Web API Server in RustyPy
# Responds with application/json formatted payloads

def api_router(path_id):
    if path_id == 1:
        return 200
    if path_id == 2:
        return 200
    return 404

port = 8080
print(port)
serve_json(port, api_router)
