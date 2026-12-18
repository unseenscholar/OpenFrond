#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentTemplate {
    Article,
    ConferenceTwoCol,
    LabReport,
    ModernCv,
    TikzEngineering,
    CheatSheet,
    SlideDeck,
    MathHomework,
}

impl DocumentTemplate {
    pub const ALL: [Self; 8] = [
        Self::Article,
        Self::ConferenceTwoCol,
        Self::LabReport,
        Self::ModernCv,
        Self::TikzEngineering,
        Self::CheatSheet,
        Self::SlideDeck,
        Self::MathHomework,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Article => "Research Article (Diagrams + Charts)",
            Self::ConferenceTwoCol => "Conference Paper (IEEE/ACM)",
            Self::LabReport => "Scientific Lab Report",
            Self::ModernCv => "Modern Academic CV",
            Self::TikzEngineering => "Engineering Drawing (TikZ)",
            Self::CheatSheet => "Technical Reference Sheet",
            Self::SlideDeck => "16:9 Slide Deck / Handout",
            Self::MathHomework => "Math Homework Sheet",
        }
    }

    pub fn category(self) -> &'static str {
        match self {
            Self::Article | Self::ConferenceTwoCol => "Academic",
            Self::LabReport | Self::CheatSheet => "Technical",
            Self::ModernCv => "Career",
            Self::TikzEngineering => "Graphics",
            Self::SlideDeck => "Slides",
            Self::MathHomework => "Academic",
        }
    }

    pub fn source(self) -> &'static str {
        match self {
            Self::Article => r##"\documentclass[11pt,a4paper]{article}
\usepackage[utf8]{inputenc}
\usepackage{amsmath,amssymb}
\usepackage{tikz}
\usepackage{pgfplots}
\pgfplotsset{compat=1.18}
\title{OpenFrond: Zero-Dependency Local LaTeX Studio}
\author{Your Name}
\date{\today}

\begin{document}
\maketitle

\tableofcontents

\section{Overview}
\label{sec:overview}

OpenFrond compiles into a \textbf{single executable} for Windows, Linux, and Android Termux. As shown in Figure~\ref{fig:pipeline} and benchmarked in Figure~\ref{fig:perf}, it provides interactive vector drawing, freehand paths, scientific plots, and instant PDF 1.4 export with zero external tools.

\section{Architecture Diagram}

\begin{figure}[htbp]
    \centering
    % openfrond-canvas: 10.0x4.0
    \begin{tikzpicture}[thick]
        \draw[blue] (0.50,3.00) rectangle (2.75,1.50);
        \node[blue] at (1.62,2.25) {WYSIWYG};
        \draw[->,black] (2.75,2.25) -- (4.00,2.25);
        \draw[teal] (4.00,3.00) rectangle (6.25,1.50);
        \node[teal] at (5.12,2.25) {LaTeX AST};
        \draw[->,black] (6.25,2.25) -- (7.50,2.25);
        \draw[red] (8.50,2.25) circle (0.85);
        \node[red] at (8.50,2.25) {PDF};
        \draw[smooth,orange,line width=1.6pt] plot coordinates { (1.00,0.90) (2.50,0.45) (4.50,0.95) (6.50,0.50) (8.20,0.85) };
    \end{tikzpicture}
    \caption{Interactive vector diagram with boxes, arrows, circles, and a smoothed freehand annotation.}
    \label{fig:pipeline}
\end{figure}

\section{Performance Evaluation}

\begin{figure}[htbp]
    \centering
    \begin{tikzpicture}
        \begin{axis}[title={Typesetting Speed vs. Document Size}, xlabel={Pages}, ylabel={Latency (ms)}, grid=major]
            \addplot[color=blue,mark=*] coordinates { (1.00,0.40) (5.00,1.10) (10.00,2.00) (20.00,3.80) };
            \addlegendentry{OpenFrond Rust}
            \addplot[color=orange,mark=*] coordinates { (1.00,4.50) (5.00,11.00) (10.00,21.50) (20.00,42.00) };
            \addlegendentry{Baseline}
        \end{axis}
    \end{tikzpicture}
    \caption{Built-in pgfplots-compatible scientific chart rendered natively to vector preview and PDF.}
    \label{fig:perf}
\end{figure}

\begin{equation}
\label{eq:maxwell}
\nabla \cdot \mathbf{E} = \frac{\rho}{\varepsilon_0}
\end{equation}

Equation~\ref{eq:maxwell} and Section~\ref{sec:overview} are resolved automatically across the document.

\end{document}
"##,
            Self::ConferenceTwoCol => r##"\documentclass[10pt,twocolumn]{article}
\usepackage[margin=0.75in]{geometry}
\usepackage{amsmath,amssymb}
\title{High-Throughput Local Authoring for Technical Manuscripts}
\author{First Author \and Second Author}
\date{\today}

\begin{document}
\maketitle

\section{Abstract}
\label{sec:abstract}

We present a self-contained single-binary workflow for authoring technical papers offline with instant vector preview, bibliography management, and zero external TeX runtime overhead.

\section{Methodology}
\label{sec:method}

Let $x_t \in \mathbb{R}^d$ denote the document state at revision $t$. Incremental AST typesetting reduces edit-to-preview latency below 5\,ms.

\begin{equation}
\label{eq:loss}
\mathcal{L}(\theta) = \frac{1}{N} \sum_{i=1}^{N} \left\| f_\theta(x_i) - y_i \right\|_2^2
\end{equation}

\section{Results}

\begin{table}[htbp]
    \centering
    \begin{tabular}{lll}
        Engine & Cold Start & Dependencies \\
        OpenFrond & 12 ms & None \\
        Cloud TeX & 1800 ms & Network + TeX Live \\
    \end{tabular}
    \caption{Comparison of authoring workflows.}
    \label{tab:bench}
\end{table}

As summarized in Table~\ref{tab:bench} and Equation~\ref{eq:loss}, local compilation eliminates cloud queue delays.

\end{document}
"##,
            Self::LabReport => r##"\documentclass[11pt]{article}
\usepackage{amsmath,amssymb}
\usepackage{pgfplots}
\title{Experimental Lab Report: Sensor Linearity}
\author{Researcher Name}
\date{\today}

\begin{document}
\maketitle

\section{Objective}

Measure and plot experimental sensor response across operating points and verify linear calibration.

\begin{figure}[htbp]
    \centering
    \begin{tikzpicture}
        \begin{axis}[title={Sensor Output}, xlabel={Trial}, ylabel={Voltage (V)}, grid=major, ybar]
            \addplot[fill=teal] coordinates { (1.00,1.20) (2.50,2.50) (3.00,3.10) (4.00,4.40) };
            \addlegendentry{Measured}
        \end{axis}
    \end{tikzpicture}
    \caption{Measured bar chart across trials.}
    \label{fig:trials}
\end{figure}

\section{Conclusion}

The measured voltage exhibits strong linearity across trials in Figure~\ref{fig:trials}.

\end{document}
"##,
            Self::ModernCv => r##"\documentclass[11pt,a4paper]{article}
\usepackage[margin=0.8in]{geometry}
\title{Alex Morgan — Curriculum Vitae}
\author{Systems Engineer · alex@example.org · github.com/alexmorgan}
\date{}

\begin{document}
\maketitle

\section*{Summary}

Systems and compiler engineer specializing in Rust, graphics pipelines, and local-first developer tools with 7+ years of production experience.

\section*{Experience}

\subsection*{Senior Systems Engineer — Meridian Labs (2023--Present)}

\begin{itemize}
    \item Architected a zero-dependency document typesetting engine in Rust achieving sub-5ms incremental preview.
    \item Led cross-platform packaging across Windows, Linux, and Android Termux with automated CI releases.
\end{itemize}

\subsection*{Software Engineer — Northstar Compute (2020--2023)}

\begin{itemize}
    \item Built high-throughput vector rendering pipelines and PDF 1.4 export modules.
    \item Reduced memory usage by 42\% through arena-allocated AST representations.
\end{itemize}

\section*{Education}

\textbf{M.S. in Computer Science}, Institute of Technology (2018--2020).

\section*{Technical Skills}

Rust, C++, Python, TypeScript, WebGPU, PDF/SVG Internals, Linux Systems, Compilers.

\end{document}
"##,
            Self::TikzEngineering => r##"\documentclass[tikz,border=12pt]{standalone}
\usetikzlibrary{arrows.meta,patterns.meta}

\begin{document}
\begin{tikzpicture}[
  x=1.2cm, y=1.2cm,
  lbl/.style={font=\sffamily\footnotesize, inner sep=2pt, color=black},
  leader/.style={line width=0.55pt, color=black},
  outline/.style={line width=1.3pt, color=black},
  hatch/.style={pattern={Lines[angle=55, distance=5.5pt, line width=0.5pt]}, pattern color=black},
  striphatch/.style={pattern={Lines[angle=-45, distance=3.5pt, line width=0.9pt]}, pattern color=black}
]

\def\housing{%
  (-3.5, 0.0) -- (-3.5, 1.4) -- (-1.4, 2.1) -- (-0.8, 2.1) --
  (-0.8, 1.1) -- (-2.6, 0.5) arc [start angle=105, end angle=180, radius=0.18] --
  (-2.74, 0.0) -- cycle
}

\fill[hatch] \housing;
\draw[outline] \housing;

\foreach \xA/\yA/\xB/\yB in {
  -3.65/0.0/-3.5/1.4,
  -0.8/1.1/-0.65/2.1%
}{
  \fill[white] (\xA,\yA) rectangle (\xB,\yB);
  \fill[striphatch] (\xA,\yA) rectangle (\xB,\yB);
  \draw[outline] (\xA,\yA) rectangle (\xB,\yB);
}

\draw[line width=0.8pt, dash pattern=on 10pt off 3.5pt on 1.5pt off 3.5pt] (0, 2.6) -- (0, -0.5);

\node[lbl, anchor=east] (n100) at (-4.1, 0.75) {100};
\draw[leader, -{Stealth[length=5pt, width=3.5pt]}]
  (n100.east) .. controls (-3.9, 0.75) and (-3.85, 0.70) .. (-3.65, 0.70);

\node[lbl, anchor=west] (n102) at (0.25, 1.65) {102};
\draw[leader] (n102.west) .. controls (-0.25, 1.65) and (-0.40, 1.60) .. (-0.65, 1.60);

\node[font=\sffamily\Large, color=black] at (-1.8, -1.1) {FIG. 1};
\end{tikzpicture}
\end{document}
"##,
            Self::CheatSheet => r##"\documentclass[10pt,a4paper]{article}
\usepackage{amsmath,amssymb}
\title{Quick Reference: Linear Algebra \& Calculus}
\author{Study Guide}
\date{\today}

\begin{document}
\maketitle

\section{Core Identities}

\begin{equation}
\label{eq:svd}
A = U \Sigma V^\top, \quad \|A\|_F = \sqrt{\sum_i \sigma_i^2}
\end{equation}

\begin{equation}
\label{eq:bayes}
P(A \mid B) = \frac{P(B \mid A) P(A)}{P(B)}
\end{equation}

\section{Common Distributions}

\begin{table}[htbp]
    \centering
    \begin{tabular}{lll}
        Distribution & Mean & Variance \\
        Normal & $\mu$ & $\sigma^2$ \\
        Exponential & $1/\lambda$ & $1/\lambda^2$ \\
        Poisson & $\lambda$ & $\lambda$ \\
    \end{tabular}
    \caption{Key probability distributions.}
    \label{tab:dist}
\end{table}

\end{document}
"##,
            Self::SlideDeck => r##"\documentclass[12pt]{article}
\usepackage{amsmath,amssymb}
\title{OpenFrond Studio: Architecture Overview}
\author{Presentation Handout (Use 16:9 Slides Paper Size)}
\date{\today}

\begin{document}
\maketitle

\section{Key Highlights}

\begin{itemize}
    \item Single-binary Rust engine across Windows, Linux, Android Termux, and standalone Android APK.
    \item Native TikZ vector compiler with hatch patterns, cubic Bezier curves, and named anchors.
    \item Zero external TeX runtime dependencies with instant PDF 1.4 export.
\end{itemize}

\newpage

\section{Core Performance Formula}

\begin{equation}
T_{\text{total}} = T_{\text{parse}} + T_{\text{layout}} + T_{\text{pdf}} < 5\text{ ms}
\end{equation}

\end{document}
"##,
            Self::MathHomework => r##"\documentclass[11pt,a4paper]{article}
\usepackage{amsmath,amssymb}
\newcommand{\R}{\mathbb{R}}
\title{Problem Set 4: Real Analysis \& Linear Algebra}
\author{Student Name}
\date{\today}

\begin{document}
\maketitle

\section*{Problem 1}

Prove that every Cauchy sequence $(x_n)$ in $\R$ is bounded.

\textbf{Proof.} Choose $\varepsilon = 1$. There exists $N \in \mathbb{N}$ such that $|x_n - x_m| < 1$ for all $n, m \geq N$. Setting $M = \max(|x_1|, \dots, |x_N|, |x_N| + 1)$ yields $|x_n| \leq M$ for all $n$.

\section*{Problem 2}

Evaluate the Gaussian integral:

\begin{equation}
\label{eq:gauss}
\int_{-\infty}^{\infty} e^{-x^2}\,dx = \sqrt{\pi}
\end{equation}

\end{document}
"##,
        }
    }
}
