# fgbudget-webui-clipboard

`copy_text(text)` puts text on the browser's clipboard and says whether it got there. A page
served without TLS has no clipboard; the answer is then `false`, never an error. The host build
always answers `false`.
