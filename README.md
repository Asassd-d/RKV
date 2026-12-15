# Fibra

A C / SysY-like language compiler written in Rust, using **LALRPOP** for parsing and **inkwell (LLVM 18.1)** for LLVM IR code generation.

## Features

- **Frontend (`src/parser.lalrpop`, `src/frontend/`)**
  - Single `int` function definition and `return <exp>;` statement
  - Single-line comments (`//`) and integer literals (decimal, octal, hexadecimal)
  - Full expression precedence chain:
    - Logical OR / AND (`||`, `&&`) with short-circuit evaluation
    - Equality & relational (`==`, `!=`, `<`, `>`, `<=`, `>=`)
    - Arithmetic (`+`, `-`, `*`, `/`, `%`) and unary (`+`, `-`, `!`)
- **LLVM IR Codegen (`src/frontend/inkwell.rs`)**
  - Generates verified LLVM IR via `inkwell`
  - Separates value evaluation (`codegen_*`) and control-flow branching (`codegen_cond_*`) for clean short-circuit IR

## Prerequisites

- Rust toolchain (Edition 2024)
- LLVM 18 (`llvm-18-dev`)
- System libraries required for linking LLVM:
  ```bash
  sudo apt install -y zlib1g-dev libzstd-dev
  ```

## Usage

```bash
cargo run -- -llvm hello.c -o hello.ll
```
