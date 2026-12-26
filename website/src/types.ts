export type HeadingItem = {
    id: string;
    text: string;
    level: number;
};

/** `rust` also holds the pages shared by every backend, such as the JSON protocol. */
export type DocsTech = 'rust' | 'php';

export type DocPage = {
    id: string;
    tech: DocsTech;
    slug: string;
    path: string;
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
