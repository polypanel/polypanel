// Copies the documentation in `docs/` into the site's content, so the pages have one source: the
// repository's Markdown stays readable on GitHub, and the site gets the same text.
//
// Each page's first `# Heading` becomes its title, links to other pages (`panels.md#login`)
// become links to their pages on the site, and the screenshots come along.
import { cpSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..', '..');
const source = join(root, 'docs');
const target = join(root, 'website', 'src', 'content', 'docs', 'docs');

// The site's slug for each page: the introduction is the docs' first page.
const slug = (file) => (file === 'README.md' ? 'introduction' : file.replace(/\.md$/, ''));

rmSync(target, { recursive: true, force: true });
mkdirSync(target, { recursive: true });

for (const file of readdirSync(source)) {
    if (!file.endsWith('.md')) continue;
    let text = readFileSync(join(source, file), 'utf8');
    const heading = text.match(/^# (.+)$/m);
    const title = heading ? heading[1].trim() : slug(file);
    if (heading) text = text.replace(heading[0], '').replace(/^\s+/, '');
    // `panels.md#login` → `../panels/#login`, from one page's folder to another's.
    text = text.replace(/\]\((?!https?:|#|\/)([\w-]+)\.md(#[\w-]+)?\)/g, (_, page, anchor = '') => `](../${slug(`${page}.md`)}/${anchor})`);
    const front = ['---', `title: ${JSON.stringify(title)}`, `editUrl: https://github.com/polypanel/polypanel/edit/main/docs/${file}`, '---', ''].join('\n');
    writeFileSync(join(target, `${slug(file)}.md`), front + text);
}

cpSync(join(source, 'screenshots'), join(target, 'screenshots'), { recursive: true });
console.log(`Synced the docs into ${target}`);
