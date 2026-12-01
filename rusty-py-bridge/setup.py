from setuptools import setup, find_packages

setup(
    name="rusty-py-bridge",
    version="0.1.0",
    packages=find_packages(),
    description="Python wheel and import hook allowing FastAPI, Flask, and Django to import .rusty modules directly",
    author="Rusty Language Authors",
)

