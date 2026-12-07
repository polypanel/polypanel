import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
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

function renderMarkdown(raw, backendPrefix) {
    const headings = [];
    const seenIds = new Map();

    // Rewrite relative `.md` links and screenshot paths.
    let md = raw
        .replace(/\]\((?:\.\.\/)?screenshots\/([^)]+)\)/g, '](/screenshots/$1)')
        .replace(/\]\((?!https?:|#|\/)php\/([\w-]+)\.md(#[\w-]+)?\)/g, (_, page, anchor = '') => {
            const slug = page === 'README' ? 'introduction' : page;
            return `](#/docs/php/${slug}${anchor})`;
        })
        .replace(/\]\((?!https?:|#|\/)\.\.\/([\w-]+)\.md(#[\w-]+)?\)/g, (_, page, anchor = '') => {
            const slug = page === 'README' ? 'introduction' : page;
            return `](#/docs/rust/${slug}${anchor})`;
        })
        .replace(/\]\((?!https?:|#|\/)([\w-]+)\.md(#[\w-]+)?\)/g, (_, page, anchor = '') => {
            const slug = page === 'README' ? 'introduction' : page;
            return `](#/docs/${backendPrefix}/${slug}${anchor})`;
        });

    let title = 'Documentation';
    const h1Match = md.match(/^#\s+(.+)$/m);
    if (h1Match) {
        title = h1Match[1].trim();
        md = md.replace(h1Match[0], '').trimStart();
    }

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
            code({ text, lang }) {
                const language = (lang || 'text').trim().toLowerCase();
                const safeCode = escapeHtml(text);
                return `<div class="code-block" data-lang="${escapeHtml(language)}"><div class="code-block-header"><span class="code-lang">${escapeHtml(language)}</span><button type="button" class="code-copy-btn" data-copy="true">Copy</button></div><pre><code class="language-${escapeHtml(language)}">${safeCode}</code></pre></div>\n`;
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
        .replace(/[#>*`_\[\]\(\)\|]/g, ' ')
        .replace(/\s+/g, ' ')
        .trim()
        .slice(0, 260);

    return { title, html, headings, excerpt };
}

function collectPages(dir, backend) {
    if (!existsSync(dir)) return [];
    const pages = [];
    for (const file of readdirSync(dir)) {
        if (!file.endsWith('.md')) continue;
        const slug = file === 'README.md' ? 'introduction' : file.replace(/\.md$/, '');
        const raw = readFileSync(join(dir, file), 'utf8');
        const rendered = renderMarkdown(raw, backend);
        pages.push({
            id: `${backend}/${slug}`,
            backend,
            slug,
            sourcePath: backend === 'php' ? `docs/php/${file}` : `docs/${file}`,
            ...rendered,
        });
    }
    return pages;
}

const rustPages = collectPages(docsDir, 'rust');
const phpPages = collectPages(join(docsDir, 'php'), 'php');

const payload = {
    generatedAt: new Date().toISOString(),
    pages: [...phpPages, ...rustPages],
};

writeFileSync(join(outDir, 'docs.json'), JSON.stringify(payload, null, 2));
console.log(`Synced ${phpPages.length} PHP docs and ${rustPages.length} Rust docs into src/generated/docs.json`);
