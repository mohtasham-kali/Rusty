import sys
from .importer import install_hook

def main():
    if len(sys.argv) < 2:
        print("Usage: rusty-py-bridge <script.py or script.rusty>")
        sys.exit(1)

    target = sys.argv[1]
    install_hook()

    if target.endswith(".rusty"):
        from .runtime import RustyRuntime
        rt = RustyRuntime()
        res = rt.run_file(target)
        if res is not None:
            print(res)
    else:
        # Run python script with hook active
        import runpy
        sys.argv.pop(0)
        runpy.run_path(target, run_name="__main__")

if __name__ == "__main__":
    main()
