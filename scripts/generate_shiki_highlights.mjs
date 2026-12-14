#!/usr/bin/env node

/**
 * Generate syntax-highlighted HTML using Shiki
 * Usage: node generate_shiki_highlights.mjs
 *
 * Token styles become CSS classes (transformerStyleToClass), never inline style
 * attributes: the page CSP has no 'unsafe-inline' for styles. The class rules are
 * committed in the shiki layer of src/css/main.css; a class the run produces that isn't
 * defined there, or any style left inline, fails the run (exit 1).
 * More grammars can be found here: https://github.com/github-linguist/linguist/tree/main/vendor/grammars
 */

import fs from 'fs/promises';
import path from 'path';
import { createHighlighter } from 'shiki';
import { transformerRenderLineNumber, transformerStyleToClass } from '@shikijs/transformers';

const THEME = 'vitesse-dark';
const CSS_FILE = 'src/css/main.css';

// One instance for the whole run, so every snippet shares one class per distinct style
// (the class name is a hash of the style) and getCSS() lists them all at the end.
const styleToClass = transformerStyleToClass({ classPrefix: 's' });

// The <pre> gets the site's shiki-pre styling instead of the theme's inline colours, and
// nothing may keep an inline style.
const preAndStyleCheck = {
    pre(node) {
        node.properties.class = (node.properties.class || '') + ' shiki-pre';
        delete node.properties.style;
    },
    root(root) {
        const visit = (node) => {
            if (node.properties?.style !== undefined) {
                throw new Error(`Inline style left on <${node.tagName}>: ${node.properties.style}`);
            }
            node.children?.forEach(visit);
        };
        visit(root);
    },
};

const LANGUAGE_MAP = {
    '.c': 'c',
    '.h': 'c',
    '.rs': 'rust',
    '.asm': 'asm',
    '.s': 'asm',
    '.py': 'python',
    '.js': 'javascript',
    '.ts': 'typescript',
    '.json': 'json',
    '.md': 'markdown',
    '.java': 'java',
    '.sh': 'bash',
    '.bash': 'bash',
    '.yaml': 'yaml',
    '.ebnf': 'ebnf',
    '.ast': 'ast-tree',
    '.tokens': 'tokens',
    '.nginx': 'nginx',
    '.conf': 'nginx',
    '.cfg': 'haproxy',
    '.prompt': 'llm-prompt',
};

// File extensions to skip (handled by other generators)
const SKIP_EXTENSIONS = ['.mmd'];

async function processDirectory(baseDir, blogPost, highlighter) {
    const snippetsDir = path.join(baseDir, 'code_snippets', blogPost);
    const outputDir = path.join(baseDir, 'www/generated', 'highlighted-shiki', blogPost);

    // Create output directory
    await fs.mkdir(outputDir, { recursive: true });

    console.log(`\nProcessing: ${blogPost}`);

    // Process each snippet
    const files = await fs.readdir(snippetsDir);

    for (const file of files) {
        const filePath = path.join(snippetsDir, file);
        const stats = await fs.stat(filePath);

        if (stats.isFile()) {
            const ext = path.extname(file);

            // Skip files handled by other generators
            if (SKIP_EXTENSIONS.includes(ext)) {
                continue;
            }

            const baseName = path.basename(file, ext);
            const language = LANGUAGE_MAP[ext] || 'text';

            console.log(`  Processing: ${file} (language: ${language})`);

            // Read the code
            let code = await fs.readFile(filePath, 'utf8');

            // Check for shiki: nolinenum directive and remove it
            const noLineNumbers = /\/\/\s*shiki:\s*nolinenum\s*\n?|#\s*shiki:\s*nolinenum\s*\n?|\/\*\s*shiki:\s*nolinenum\s*\*\/\s*\n?/.test(code);

            // Remove the shiki directive from the code
            const cleanCode = code.replace(/\/\/\s*shiki:\s*nolinenum\s*\n?|#\s*shiki:\s*nolinenum\s*\n?|\/\*\s*shiki:\s*nolinenum\s*\*\/\s*\n?/g, '');

            // Generate highlighted HTML: pre first (it drops the pre's style before
            // styleToClass would turn it into a class), then token classes and line numbers
            let html = highlighter.codeToHtml(cleanCode, {
                lang: language,
                theme: THEME,
                transformers: [
                    preAndStyleCheck,
                    styleToClass,
                    ...(noLineNumbers ? [] : [transformerRenderLineNumber({ classLineNumber: 'ln' })])
                ]
            });

            // Encode the clean code (without directive) in base64 for safe embedding
            const encodedCode = Buffer.from(cleanCode).toString('base64');

            // Wrap in a container with a copy button (using classes instead of inline styles)
            const wrappedHtml = `<div class="shiki-container">
${html}
<button class="shiki-copy" data-action="copy" data-code="${encodedCode}" aria-label="Copy code to clipboard">Copy</button>
</div>`;

            // Save the output
            const outputFile = path.join(outputDir, `${baseName}.html`);
            await fs.writeFile(outputFile, wrappedHtml);

            console.log(`    -> ${outputFile}`);
        }
    }
}

// ".x{a:1;b:2}" -> "  .x { a: 1; b: 2; }", as main.css writes rules
function pretty(rule) {
    const [selector, body] = rule.slice(0, -1).split('{');
    return `  ${selector} { ${body.split(';').map(d => d.replace(':', ': ') + ';').join(' ')} }`;
}

// Every class the run produced must be defined, exactly, in the shiki layer of main.css.
async function checkCss(baseDir) {
    // Compare ignoring whitespace and a final ';', so main.css can format the rules normally
    const normalize = (text) => text.replace(/\s+/g, '').replaceAll(';}', '}');
    // Without comments, so a commented-out rule doesn't count as defined
    const source = (await fs.readFile(path.join(baseDir, CSS_FILE), 'utf8')).replace(/\/\*[\s\S]*?\*\//g, '');
    const css = normalize(source);
    const rules = styleToClass.getCSS().split('}').filter(Boolean).map(r => r + '}');
    if (rules.length !== styleToClass.getClassRegistry().size) {
        throw new Error(`transformerStyleToClass gave ${rules.length} CSS rule(s) for ${styleToClass.getClassRegistry().size} class(es)`);
    }
    const missing = rules.filter(rule => !css.includes(normalize(rule)));
    if (missing.length > 0) {
        throw new Error(`${CSS_FILE} lacks ${missing.length} token class rule(s); add them to its shiki layer:\n` +
            missing.map(pretty).join('\n'));
    }
    // Committed rules no snippet uses any more are only dead weight: say so, don't fail.
    const produced = new Set(styleToClass.getClassRegistry().keys());
    const committed = [...css.matchAll(/\.(s[0-9a-z]{6})\{/g)].map(m => m[1]);
    const unused = committed.filter(c => !produced.has(c));
    if (unused.length > 0) {
        console.warn(`Warning: unused token classes in ${CSS_FILE}: ${unused.join(', ')}`);
    }
}

async function generateHighlights() {
    const baseDir = process.cwd();
    const codeSnippetsDir = path.join(baseDir, 'code_snippets');

    try {
        // Check if code_snippets directory exists
        await fs.access(codeSnippetsDir);

        // Get all directories in code_snippets
        const entries = await fs.readdir(codeSnippetsDir, { withFileTypes: true });
        const directories = entries.filter(entry => entry.isDirectory()).map(entry => entry.name);

        if (directories.length === 0) {
            console.log('No directories found in code_snippets/');
            return;
        }

        console.log(`Found ${directories.length} blog post(s) to process`);

        // Load custom grammars from scripts/grammars/
        const grammarsDir = path.join(baseDir, 'scripts', 'grammars');
        const astTreeGrammar = JSON.parse(await fs.readFile(path.join(grammarsDir, 'ast-tree.json'), 'utf8'));
        const tokensGrammar = JSON.parse(await fs.readFile(path.join(grammarsDir, 'tokens.json'), 'utf8'));
        const llmPromptGrammar = JSON.parse(await fs.readFile(path.join(grammarsDir, 'llm-prompt.json'), 'utf8'));
        const haproxyGrammar = JSON.parse(await fs.readFile(path.join(grammarsDir, 'haproxy.json'), 'utf8'));
        // Vendored: Alhadis/language-grammars ebnf.cson @ daa8548, converted to JSON (ISC, ebnf.LICENSE.txt)
        const ebnfGrammar = JSON.parse(await fs.readFile(path.join(grammarsDir, 'ebnf.json'), 'utf8'));

        // Initialize Shiki highlighter once for all directories
        const highlighter = await createHighlighter({
            themes: [THEME],
            langs: [
                'c', 'rust', 'python', 'javascript', 'typescript', 'json', 'markdown', 'bash', 'asm', 'yaml', 'java', 'nginx',
                {
                    ...ebnfGrammar,
                    name: 'ebnf',
                    scopeName: ebnfGrammar.scopeName || 'source.ebnf'
                },
                astTreeGrammar,
                tokensGrammar,
                llmPromptGrammar,
                haproxyGrammar
            ]
        });

        // Process each directory
        for (const blogPost of directories) {
            await processDirectory(baseDir, blogPost, highlighter);
        }

        await checkCss(baseDir);

        console.log('\n✓ Shiki highlight generation complete!');
        console.log(`Processed ${directories.length} blog post(s)`);

    } catch (error) {
        console.error(error.stack || String(error));
        process.exit(1);
    }
}

if (process.argv.length > 2) {
    console.log('Usage: node generate_shiki_highlights.mjs');
    console.log(`Processes every directory in code_snippets/ with the ${THEME} theme.`);
    process.exit(1);
}

generateHighlights();
