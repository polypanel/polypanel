export type HeadingItem = {
    id: string;
    text: string;
    level: number;
};

export type DocPage = {
    id: string;
    slug: string;
    sourcePath: string;
    title: string;
    html: string;
    headings: HeadingItem[];
    excerpt: string;
    readingMinutes: number;
};

export type DocsManifest = {
    generatedAt: string;
    pages: DocPage[];
};
