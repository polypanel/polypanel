import type { Backend } from './navigation';

export type HeadingItem = {
    id: string;
    text: string;
    level: number;
};

export type DocPage = {
    id: string;
    backend: Backend;
    slug: string;
    sourcePath: string;
    title: string;
    html: string;
    headings: HeadingItem[];
    excerpt: string;
};

export type DocsManifest = {
    generatedAt: string;
    pages: DocPage[];
};
