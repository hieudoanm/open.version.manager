import type { Metadata } from 'next';
import { notFound } from 'next/navigation';
import { DOC_SECTIONS, getDocPages, type DocPage } from '@/lib/docs';
import { SITE_URL } from '@/lib/site';
import DocsSearch from '@/components/molecules/DocsSearch';
import DocsTemplate from '@/components/templates/DocsTemplate';
import type { JSX } from 'react';

export const generateStaticParams = () =>
  getDocPages().map((p) => ({
    slug: p.slug === '' ? [] : p.slug.split('/'),
  }));

const findDoc = (slug: string[]): DocPage | undefined => {
  const key = slug.join('/');
  return getDocPages().find((p) => p.slug === key);
};

interface DocsPageProps {
  params: Promise<{ slug?: string[] }>;
}

export const generateMetadata = async ({
  params,
}: DocsPageProps): Promise<Metadata> => {
  const { slug = [] } = await params;
  const doc = findDoc(slug);
  const canonical = slug.length ? `/docs/${slug.join('/')}/` : '/docs/';
  const description = doc?.text.replace(/\s+/g, ' ').trim().slice(0, 160);
  return {
    title: doc ? doc.title : 'Docs',
    description,
    alternates: { canonical },
  };
};

const DocsPage = async ({ params }: DocsPageProps): Promise<JSX.Element> => {
  const { slug = [] } = await params;
  const pages = getDocPages();
  const doc = findDoc(slug);
  if (!doc) notFound();

  const docUrl = slug.length
    ? `${SITE_URL}docs/${slug.join('/')}/`
    : `${SITE_URL}docs/`;
  const articleSchema = {
    '@context': 'https://schema.org',
    '@type': 'TechArticle',
    headline: doc.title,
    description: doc.text.replace(/\s+/g, ' ').trim().slice(0, 160),
    url: docUrl,
    inLanguage: 'en-US',
    isPartOf: {
      '@type': 'WebSite',
      name: 'OpenVM Documentation',
      url: `${SITE_URL}docs/`,
    },
  };
  const breadcrumbSchema = {
    '@context': 'https://schema.org',
    '@type': 'BreadcrumbList',
    itemListElement: [
      { '@type': 'ListItem', position: 1, name: 'Home', item: SITE_URL },
      {
        '@type': 'ListItem',
        position: 2,
        name: 'Documentation',
        item: `${SITE_URL}docs/`,
      },
      { '@type': 'ListItem', position: 3, name: doc.title, item: docUrl },
    ],
  };

  return (
    <>
      <script
        type="application/ld+json"
        dangerouslySetInnerHTML={{ __html: JSON.stringify(articleSchema) }}
      />
      <script
        type="application/ld+json"
        dangerouslySetInnerHTML={{ __html: JSON.stringify(breadcrumbSchema) }}
      />
      <DocsTemplate
        doc={doc}
        pages={pages}
        sections={DOC_SECTIONS}
        search={<DocsSearch />}
      />
    </>
  );
};

export default DocsPage;
