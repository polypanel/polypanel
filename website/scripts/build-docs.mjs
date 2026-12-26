import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, posix, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Marked } from 'marked';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const docsDir = resolve(root, '..', 'docs');
const outDir = join(root, 'src', 'generated');
const publicShots = join(root, 'public', 'screenshots');

mkdirSync(outDir, { recursive: true });

if (existsSync(join(docsDir, 'screenshots'))) {
    cpSync(join(docsDir, 'screenshots'), publicShots, { recursive: true });
}

function slugify(text) {
    return text
        .toLowerCase()
        .replace(/<[^>]+>/g, '')
        .replace(/[`*_~]/g, '')
        .replace(/&#39;|'/g, '')
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-+|-+$/g, '');
}

function escapeHtml(str) {
    return str
        .replace(/&/g, '&amp;')
        .replace(/</g, '&lt;')
        .replace(/>/g, '&gt;')
        .replace(/"/g, '&quot;');
}

/**
 * Lightweight zero-dependency build-time syntax highlighter.
 * Produces clean <span class="tok-*"> markup for Rust, PHP, TS/JS/TSX, Shell, TOML, CSS, JSON.
 */
function highlightCode(code, lang) {
    const l = (lang || 'text').toLowerCase();

    if (l === 'text' || l === 'plain' || l === 'plaintext') {
        return escapeHtml(code);
    }

    const tokenPatterns = getPatterns(l);
    if (!tokenPatterns) {
        return escapeHtml(code);
    }

    const combined = new RegExp(
        tokenPatterns.map((p) => `(${p.regex.source})`).join('|'),
        'gm'
    );

    let out = '';
    let lastIndex = 0;
    let match;

    while ((match = combined.exec(code)) !== null) {
        if (match.index > lastIndex) {
            out += escapeHtml(code.slice(lastIndex, match.index));
        }

        let matchedType = null;
        for (let i = 0; i < tokenPatterns.length; i++) {
            if (match[i + 1] !== undefined) {
                matchedType = tokenPatterns[i].type;
                break;
            }
        }

        const text = escapeHtml(match[0]);
        if (matchedType) {
            out += `<span class="tok-${matchedType}">${text}</span>`;
        } else {
            out += text;
        }
        lastIndex = combined.lastIndex;
    }

    if (lastIndex < code.length) {
        out += escapeHtml(code.slice(lastIndex));
    }

    return out;
}

function getPatterns(lang) {
    if (lang === 'rust' || lang === 'rs') {
        return [
            { type: 'comment', regex: /\/\/[^\n]*|\/\*[\s\S]*?\*\// },
            { type: 'attr', regex: /#!?\[[^\]]+\]/ },
            { type: 'string', regex: /r#*"[\s\S]*?"#*|"(?:\\.|[^"\\])*"/ },
            { type: 'lifetime', regex: /'[a-zA-Z_][a-zA-Z0-9_]*/ },
            {
                type: 'keyword',
                regex: /\b(?:as|async|await|break|const|continue|crate|dyn|else|enum|extern|false|fn|for|if|impl|in|let|loop|match|mod|move|mut|pub|ref|return|self|Self|static|struct|super|trait|true|type|unsafe|use|where|while)\b/,
            },
            { type: 'macro', regex: /\b[a-z_][a-z0-9_]*!/ },
            { type: 'type', regex: /\b[A-Z][A-Za-z0-9_]*\b/ },
            { type: 'number', regex: /\b\d+(?:\.\d+)?(?:_[a-zA-Z0-9]+)?\b/ },
            { type: 'fn', regex: /\b[a-z_][a-z0-9_]*(?=\s*(?:::<[^>]+>)?\s*\()/ },
        ];
    }

    if (lang === 'php') {
        return [
            { type: 'comment', regex: /\/\/[^\n]*|\/\*[\s\S]*?\*\// },
            { type: 'string', regex: /'(?:\\.|[^'\\])*'|"(?:\\.|[^"\\])*"/ },
            { type: 'attr', regex: /\$[a-zA-Z_][a-zA-Z0-9_]*/ },
            {
                type: 'keyword',
                regex: /\b(?:array|bool|class|else|extends|false|float|fn|foreach|function|if|implements|int|namespace|new|null|object|private|protected|public|return|static|string|true|use|void)\b/,
            },
            { type: 'type', regex: /\b[A-Z][A-Za-z0-9_]*\b/ },
            { type: 'number', regex: /\b\d+(?:\.\d+)?\b/ },
            { type: 'fn', regex: /\b[a-z_][a-zA-Z0-9_]*(?=\s*\()/ },
        ];
    }

    if (['ts', 'tsx', 'js', 'jsx', 'typescript', 'javascript'].includes(lang)) {
        return [
            { type: 'comment', regex: /\/\/[^\n]*|\/\*[\s\S]*?\*\// },
            { type: 'string', regex: /`(?:\\.|[^`\\])*`|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'/ },
            {
                type: 'keyword',
                regex: /\b(?:as|async|await|break|case|catch|class|const|continue|default|delete|else|enum|export|extends|false|finally|for|from|function|if|implements|import|in|instanceof|interface|let|new|null|of|private|protected|public|readonly|return|static|super|switch|this|throw|true|try|type|typeof|undefined|var|void|while)\b/,
            },
            { type: 'type', regex: /\b[A-Z][A-Za-z0-9_]*\b/ },
            { type: 'number', regex: /\b\d+(?:\.\d+)?\b/ },
            { type: 'fn', regex: /\b[a-z_$][a-zA-Z0-9_$]*(?=\s*\()/ },
        ];
    }

    if (lang === 'json' || lang === 'jsonc') {
        return [
            { type: 'comment', regex: /\/\/[^\n]*|\/\*[\s\S]*?\*\// },
            { type: 'attr', regex: /"(?:\\.|[^"\\])*"(?=\s*:)/ },
            { type: 'string', regex: /"(?:\\.|[^"\\])*"/ },
            { type: 'keyword', regex: /\b(?:true|false|null)\b/ },
            { type: 'number', regex: /-?\b\d+(?:\.\d+)?(?:[eE][+-]?\d+)?\b/ },
        ];
    }

    if (lang === 'toml' || lang === 'ini') {
        return [
            { type: 'comment', regex: /#[^\n]*/ },
            { type: 'attr', regex: /^\[[^\]]+\]/ },
            { type: 'string', regex: /"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'/ },
            { type: 'keyword', regex: /\b(?:true|false)\b/ },
            { type: 'number', regex: /\b\d+(?:\.\d+)?\b/ },
            { type: 'fn', regex: /^[a-zA-Z0-9_.-]+(?=\s*=)/ },
        ];
    }

    if (lang === 'css') {
        return [
            { type: 'comment', regex: /\/\*[\s\S]*?\*\// },
            { type: 'attr', regex: /@[a-z-]+/ },
            { type: 'string', regex: /"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'/ },
            { type: 'keyword', regex: /--[a-zA-Z0-9-]+/ },
            { type: 'number', regex: /\b\d+(?:\.\d+)?(?:px|rem|em|%|vh|vw|s|ms)?\b/ },
        ];
    }

    if (['shell', 'sh', 'bash', 'zsh', 'console'].includes(lang)) {
        return [
            { type: 'comment', regex: /#[^\n]*/ },
            { type: 'string', regex: /"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'/ },
            { type: 'attr', regex: /--?[a-zA-Z0-9_-]+/ },
            { type: 'keyword', regex: /\b(?:cargo|composer|php|artisan|npm|npx|git|cd|export|run|install|build|test|dev)\b/ },
            { type: 'fn', regex: /\b(?:make:[a-z0-9-]+|polypanel:[a-z0-9-]+)\b/ },
        ];
    }

    return null;
}

function estimateReadingMinutes(markdown) {
    const words = markdown
        .replace(/```[\s\S]*?```/g, ' ')
        .replace(/[#>*`_\[\]\(\)\|]/g, ' ')
        .trim()
        .split(/\s+/)
        .filter(Boolean).length;
    return Math.max(1, Math.ceil(words / 210));
}

const repoUrl = 'https://github.com/polypanel/polypanel/tree/main';

/** The site's path of a page in `docs/` (Rust, and shared pages) or `docs/php/`. */
function pagePath(tech, page) {
    const base = `/${tech}/docs`;
    if (page === 'README') return base;
    if (tech === 'rust' && page === 'frontend') return '/react/docs';
    return `${base}/${page}`;
}

/** Rewrites a relative link of a page in `docs/` or `docs/php/` to the site or to GitHub. */
function rewriteLink(tech, href) {
    const [target, anchor] = href.split('#');
    const hash = anchor ? `#${anchor}` : '';
    const fromRoot = posix.join(tech === 'php' ? 'docs/php' : 'docs', target);

    const doc = fromRoot.match(/^docs\/(php\/)?([\w-]+)\.md$/);
    if (doc) return pagePath(doc[1] ? 'php' : 'rust', doc[2]) + hash;

    const shot = fromRoot.match(/^(?:docs\/)?screenshots\/(.+)$/);
    if (shot) return `/screenshots/${shot[1]}`;

    return `${repoUrl}/${fromRoot}${hash}`;
}

function renderMarkdown(raw, tech) {
    const headings = [];
    const seenIds = new Map();

    let md = raw.replace(/\r\n/g, '\n');

    let title = 'Documentation';
    const h1Match = md.match(/^#\s+(.+)$/m);
    if (h1Match) {
        title = h1Match[1].trim();
        md = md.replace(h1Match[0], '').trimStart();
    }

    const readingMinutes = estimateReadingMinutes(md);

    const marked = new Marked({
        gfm: true,
        breaks: false,
        renderer: {
            heading({ tokens, depth }) {
                const text = this.parser.parseInline(tokens);
                const plain = text.replace(/<[^>]+>/g, '');
                let id = slugify(plain) || 'section';
                const count = seenIds.get(id) ?? 0;
                seenIds.set(id, count + 1);
                if (count > 0) id = `${id}-${count}`;
                if (depth === 2 || depth === 3) {
                    headings.push({ id, text: plain, level: depth });
                }
                return `<h${depth} id="${id}"><a class="heading-anchor" href="#${id}" aria-hidden="true">#</a>${text}</h${depth}>\n`;
            },
            link({ href, title: linkTitle, tokens }) {
                const url = /^(?:[a-z]+:|#|\/)/i.test(href) ? href : rewriteLink(tech, href);
                const titleAttr = linkTitle ? ` title="${escapeHtml(linkTitle)}"` : '';
                return `<a href="${escapeHtml(url)}"${titleAttr}>${this.parser.parseInline(tokens)}</a>`;
            },
            image({ href, title: imageTitle, text }) {
                const url = /^(?:[a-z]+:|\/)/i.test(href) ? href : rewriteLink(tech, href);
                const titleAttr = imageTitle ? ` title="${escapeHtml(imageTitle)}"` : '';
                return `<img src="${escapeHtml(url)}" alt="${escapeHtml(text)}"${titleAttr}>`;
            },
            code({ text, lang }) {
                const language = (lang || 'text').trim().toLowerCase();
                const highlighted = highlightCode(text, language);
                const displayLang = language === 'shell' ? 'bash' : language;
                return `<div class="code-block" data-lang="${escapeHtml(displayLang)}"><div class="code-block-header"><div class="code-block-dots"><span></span><span></span><span></span><span class="code-lang">${escapeHtml(displayLang)}</span></div><button type="button" class="code-copy-btn" data-copy="true">Copy</button></div><pre><code class="language-${escapeHtml(displayLang)}">${highlighted}</code></pre></div>\n`;
            },
            blockquote({ tokens }) {
                const body = this.parser.parse(tokens);
                let tone = 'note';
                if (/>\s*(?:<strong>)?(?:Warning|Caution)/i.test(body)) tone = 'warning';
                else if (/>\s*(?:<strong>)?(?:Tip|Pro tip)/i.test(body)) tone = 'tip';
                else if (/>\s*(?:<strong>)?(?:Important)/i.test(body)) tone = 'important';
                return `<blockquote class="callout callout-${tone}">${body}</blockquote>\n`;
            },
            table(token) {
                const header = token.header
                    .map((cell) => `<th>${this.parser.parseInline(cell.tokens)}</th>`)
                    .join('');
                const body = token.rows
                    .map(
                        (row) =>
                            `<tr>${row.map((cell) => `<td>${this.parser.parseInline(cell.tokens)}</td>`).join('')}</tr>`
                    )
                    .join('');
                return `<div class="table-wrap"><table><thead><tr>${header}</tr></thead><tbody>${body}</tbody></table></div>\n`;
            },
        },
    });

    const html = marked.parse(md);
    const excerpt = md
        .replace(/```[\s\S]*?```/g, '')
        .replace(/!\[[^\]]*\]\([^)]*\)/g, '')
        .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1')
        .replace(/[#>*`_\[\]\(\)\|]/g, ' ')
        .replace(/\s+/g, ' ')
        .trim()
        .slice(0, 260);

    return { title, html, headings, excerpt, readingMinutes };
}

function collectPages(dir, tech) {
    if (!existsSync(dir)) return [];
    const pages = [];
    for (const file of readdirSync(dir)) {
        if (!file.endsWith('.md')) continue;
        const slug = file === 'README.md' ? 'introduction' : file.replace(/\.md$/, '');
        const raw = readFileSync(join(dir, file), 'utf8');
        const rendered = renderMarkdown(raw, tech);
        pages.push({
            id: `${tech}/${slug}`,
            tech,
            slug,
            path: pagePath(tech, file.replace(/\.md$/, '')),
            sourcePath: tech === 'php' ? `docs/php/${file}` : `docs/${file}`,
            ...rendered,
        });
    }
    return pages;
}

const pages = [...collectPages(docsDir, 'rust'), ...collectPages(join(docsDir, 'php'), 'php')];

const payload = {
    generatedAt: new Date().toISOString(),
    pages,
};

writeFileSync(join(outDir, 'docs.json'), JSON.stringify(payload, null, 2));
console.log(`Synced ${pages.length} documentation pages into src/generated/docs.json`);
