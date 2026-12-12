# fgbudget-sealed

Seals a credential with XChaCha20-Poly1305 and a fresh random nonce. Callers supply
a 32-byte key and an associated-data string that binds the value to its row and purpose.
The bank access URL representation remains version 1. Neither keys nor opened values
are included in diagnostics.
