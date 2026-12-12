# fgbudget-reference-pdf

Extracts selectable text for Reference Data when the server enables PDF import.
The handler resolves the budget and checks the signed-in writer before it reads the body.
One permit covers the upload and the child process. Another upload gets a busy response.

The server starts a copy of its executable with an empty environment and anonymous pipes.
Before reading input, the single-threaded Linux child installs resource limits and a seccomp
allowlist. It can read stdin, write stdout and allocate memory. File opens, network calls,
process creation and executable memory mappings are denied. The server refuses extraction
when it cannot install the filter.

The input limit is 4 MiB and 32 pages. The parser uses strict loading and a 1 MiB
decompression budget per stream. The process has a 256 MiB address space and three CPU
seconds. The parent enforces a five-second deadline and caps stdout at four bytes per
configured text character. Encrypted PDFs and PDFs without selectable text are rejected.

The server uses the Rust lopdf text extractor. It does not render pages, run scripts,
perform OCR, or keep the original file. Text order follows the PDF's text layer.
