# OpenFrond

A WYSIWYM LaTeX IDE written in Rust built for Windows, Linux, and Android. It lets you edit visually and export to PDF without installing TeX Live, MikTeX, or Poppler.

# Why?

I wanted to draw LaTeX figures on the go on my android tab but didn't find anything that ticked all the boxes. Had this built by Gemini Neon.

# What's Inside

- Visual + Raw LaTeX Editing: Switch between a block-based visual editor and a monospace code editor. They stay in sync through a live bidirectional AST, with undo/redo, find & replace, a document outline, and live word/page counts.

- Vector Canvas: Draw simple geometries and text labels with grid snapping. Click anything to drag, resize via handles, recolor, duplicate, or delete it. There's also a freehand pen tool for mouse, touch, or stylus.

- Charts & Plots: Build line charts, bar charts, and scatter plots inside the document with multi-series data, axis labels, gridlines, and legends.

- References & Navigation: Automatic \ref{...} and \label{...} resolution across sections, equations, figures, charts, and tables. Includes live \cite{...} BibTeX bibliography generation, \tableofcontents rendering, and live syntax/reference checks.

- PDF 1.4 Exporter: Vector PDF generation.

- Embedded WebUI / PWA (--web): Runs a lightweight HTTP/1.1 server from the binary.

# Building from Source

- Windows: .\packaging\windows\build-windows.ps1
- Linux: ./packaging/linux/build-linux.sh 
- Android Termux: bash packaging/termux/build-termux.sh

# More features to come
