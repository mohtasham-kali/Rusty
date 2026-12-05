export const defaultOptions = {
  tabWidth: 4,
};

export const languages = [
  {
    name: "Rusty",
    parsers: ["rusty-parser"],
    extensions: [".rusty"],
    vscodeLanguageIds: ["rusty"],
  },
];

/**
 * Computes net `{` / `}` brace balance on a single line while ignoring
 * string literals and `//` line comments.
 */
function analyzeLineBraces(trimmed) {
  let opens = 0;
  let closes = 0;
  let leadingCloses = 0;
  let seenNonClose = false;
  let inString = null;
  let escaped = false;

  for (let i = 0; i < trimmed.length; i++) {
    const ch = trimmed[i];
    const next = trimmed[i + 1];

    if (inString) {
      if (escaped) {
        escaped = false;
      } else if (ch === "\\") {
        escaped = true;
      } else if (ch === inString) {
        inString = null;
      }
      continue;
    }

    if (ch === "/" && next === "/") {
      break;
    }

    if (ch === '"' || ch === "'") {
      inString = ch;
      seenNonClose = true;
      continue;
    }

    if (ch === "}") {
      closes++;
      if (!seenNonClose) {
        leadingCloses++;
      }
    } else if (ch === "{") {
      opens++;
      seenNonClose = true;
    } else if (!/\s/.test(ch)) {
      seenNonClose = true;
    }
  }

  return { opens, closes, leadingCloses };
}

function getIndentUnit(options) {
  if (options?.useTabs) {
    return "\t";
  }
  const width = typeof options?.tabWidth === "number" ? options.tabWidth : 4;
  return " ".repeat(width);
}

function formatPyBlockLines(rawLines, baseIndent) {
  const nonEmpty = rawLines.filter((l) => l.trim().length > 0);
  const minIndent = nonEmpty.reduce((min, l) => {
    const leading = l.match(/^[ \t]*/)[0].length;
    return Math.min(min, leading);
  }, Infinity);

  const safeMin = minIndent === Infinity ? 0 : minIndent;
  return rawLines.map((l) => {
    const rtrimmed = l.replace(/[ \t]+$/, "");
    if (rtrimmed.trim().length === 0) {
      return "";
    }
    return baseIndent + rtrimmed.slice(safeMin);
  });
}

export const parsers = {
  "rusty-parser": {
    parse(text) {
      const normalized = text.replace(/\r\n?/g, "\n");
      return {
        type: "Program",
        body: normalized.split("\n"),
        length: text.length,
      };
    },
    astFormat: "rusty-ast",
    locStart: () => 0,
    locEnd: (node) => node.length ?? 0,
  },
};

export const printers = {
  "rusty-ast": {
    print(path, options) {
      const node = path.getValue();
      const indentUnit = getIndentUnit(options);
      const lines = node.body;

      const output = [];
      let indentLevel = 0;
      let i = 0;

      while (i < lines.length) {
        const raw = lines[i].replace(/[ \t]+$/, "");
        const trimmed = raw.trim();

        // Collapse consecutive blank lines
        if (trimmed === "") {
          if (output.length > 0 && output[output.length - 1] !== "") {
            output.push("");
          }
          i++;
          continue;
        }

        const { opens, closes, leadingCloses } = analyzeLineBraces(trimmed);

        // Dedent for leading closing braces (e.g. `}` or `} else {`)
        if (leadingCloses > 0) {
          indentLevel = Math.max(0, indentLevel - leadingCloses);
        }

        // Handle embedded `py { ... }` blocks while preserving Python indentation
        if (/^py\s*\{$/.test(trimmed)) {
          output.push(indentUnit.repeat(indentLevel) + "py {");
          const pyInnerLines = [];
          let braceDepth = 1;
          i++;

          while (i < lines.length && braceDepth > 0) {
            const innerRaw = lines[i].replace(/[ \t]+$/, "");
            const innerTrimmed = innerRaw.trim();
            const innerBraces = analyzeLineBraces(innerTrimmed);
            const nextDepth = braceDepth + innerBraces.opens - innerBraces.closes;

            if (nextDepth <= 0 && innerTrimmed === "}") {
              braceDepth = 0;
              break;
            }
            pyInnerLines.push(innerRaw);
            braceDepth = nextDepth;
            i++;
          }

          const formattedPy = formatPyBlockLines(
            pyInnerLines,
            indentUnit.repeat(indentLevel + 1)
          );
          while (formattedPy.length > 0 && formattedPy[0] === "") {
            formattedPy.shift();
          }
          while (
            formattedPy.length > 0 &&
            formattedPy[formattedPy.length - 1] === ""
          ) {
            formattedPy.pop();
          }
          output.push(...formattedPy);
          output.push(indentUnit.repeat(indentLevel) + "}");
          i++;
          continue;
        }

        output.push(indentUnit.repeat(indentLevel) + trimmed);

        // Adjust indent level for remaining net braces on this line
        const remainingCloses = Math.max(0, closes - leadingCloses);
        indentLevel = Math.max(0, indentLevel + opens - remainingCloses);
        i++;
      }

      while (output.length > 0 && output[output.length - 1] === "") {
        output.pop();
      }

      return output.length > 0 ? output.join("\n") + "\n" : "";
    },
  },
};

export default {
  defaultOptions,
  languages,
  parsers,
  printers,
};
