import type { Metadata, NextPage } from 'next';
import type { FC } from 'react';
import {
  PiArrowClockwise,
  PiBracketsCurly,
  PiDownloadSimple,
  PiGitBranch,
  PiHardDrives,
  PiLock,
  PiPlugsConnected,
  PiTerminalWindow,
} from 'react-icons/pi';
import CTA from '@/components/molecules/CTA';
import Features, { type Feature } from '@/components/molecules/Features';
import Hero from '@/components/molecules/Hero';
import SectionHead from '@/components/molecules/SectionHead';
import Terminal from '@/components/molecules/Terminal';

export const metadata: Metadata = {
  alternates: {
    canonical: '/',
    types: {
      'text/markdown': [
        { url: '/index.md', title: 'OpenVM overview in Markdown' },
      ],
    },
  },
};

const GITHUB = 'https://github.com/hieudoanm/open.version.manager';

const FEATURES: Feature[] = [
  {
    icon: PiDownloadSimple,
    title: 'Install any tool version',
    body: 'Fetch Node.js, Python, Go, Rust, Java and hundreds of other runtimes and CLI tools from a curated plugin registry.',
  },
  {
    icon: PiGitBranch,
    title: 'Pin per project',
    body: 'Declare exact versions in a .ovm.toml (or .tool-versions) file and every shell in that directory resolves the right runtime automatically.',
  },
  {
    icon: PiTerminalWindow,
    title: 'Shims, not PATH hacks',
    body: 'A single shim directory on PATH dispatches to the pinned version — no eval lines, no shell rc edits, works in any terminal.',
  },
  {
    icon: PiLock,
    title: 'Deterministic lockfiles',
    body: 'ovm lock records resolved versions and checksums so installs reproduce exactly on every machine and in CI.',
  },
  {
    icon: PiPlugsConnected,
    title: 'Plugin registry',
    body: 'Backends for core plugins plus custom plugins defined in TOML — add a new tool without touching the binary.',
  },
  {
    icon: PiHardDrives,
    title: 'Local-first cache',
    body: 'Downloads are cached once and reused across projects; switching versions is instant because installs are content-addressed.',
  },
  {
    icon: PiArrowClockwise,
    title: 'Fast upgrades',
    body: 'ovm outdated and ovm upgrade keep every project current with one command, with per-tool hold support.',
  },
  {
    icon: PiBracketsCurly,
    title: 'Single static binary',
    body: 'Written in Rust with no runtime dependencies — one small binary for macOS, Linux and Windows.',
  },
];

const INSTALL_LINES = [
  '$ git clone https://github.com/hieudoanm/open.version.manager',
  '$ cd open.version.manager && cargo install --path crates/ovm-cli --bin ovm',
  '$ ovm install node@22 python@3.13',
  '    installed node 22.14.0 → ~/.ovm/installs/node/22.14.0',
  '    installed python 3.13.1 → ~/.ovm/installs/python/3.13.1',
  '$ ovm use node@22',
  '    ~/.ovm/config.toml updated',
  '$ node --version',
  'v22.14.0',
];

const FAQS = [
  {
    question: 'What is OpenVM?',
    answer:
      'OpenVM is an open-source version manager for developer tools and language runtimes, written in Rust. It installs, pins and switches versions of Node.js, Python, Go, Rust and other tools from a single fast CLI.',
  },
  {
    question: 'How is OpenVM different from nvm or asdf?',
    answer:
      'OpenVM manages many tools in one tool instead of one tool per manager. Versions are pinned per project in a config file, resolved through shims on PATH, and recorded in a lockfile so installs are reproducible.',
  },
  {
    question: 'Which tools does OpenVM support?',
    answer:
      'Core plugins cover Node.js, Python, Go, Rust, Java, Ruby and common CLI utilities. Custom plugins can be defined in TOML for anything else.',
  },
  {
    question: 'Does OpenVM modify my shell configuration?',
    answer:
      'No. OpenVM uses a shim directory on PATH. You add it once to your shell profile, and OpenVM never rewrites rc files when you switch versions.',
  },
  {
    question: 'Is OpenVM free and open source?',
    answer:
      'Yes. OpenVM is MIT licensed and built from source with Cargo. It has no accounts, telemetry or cloud services — everything runs locally.',
  },
];

const FAQ_JSON_LD = {
  '@context': 'https://schema.org',
  '@type': 'FAQPage',
  mainEntity: FAQS.map((faq) => ({
    '@type': 'Question',
    name: faq.question,
    acceptedAnswer: {
      '@type': 'Answer',
      text: faq.answer,
    },
  })),
};

const TermRow: FC<{ prompt?: boolean; children: string }> = ({
  prompt = false,
  children,
}) => (
  <div className="flex gap-3 px-4 py-1.5 font-mono text-sm">
    {prompt && <span className="text-primary">$</span>}
    <span className="text-base-content/80 whitespace-pre">{children}</span>
  </div>
);

const CliPreview: FC = () => (
  <div className="border-base-300 bg-base-200 overflow-hidden rounded-2xl border shadow-xl">
    <div className="border-base-300 flex items-center gap-2 border-b px-4 py-3">
      <span className="bg-base-content/25 h-2.5 w-2.5 rounded-full" />
      <span className="bg-base-content/25 h-2.5 w-2.5 rounded-full" />
      <span className="bg-base-content/25 h-2.5 w-2.5 rounded-full" />
      <span className="text-base-content/60 ml-2 text-xs font-medium">
        ovm — zsh
      </span>
    </div>
    <div className="bg-base-100 py-3">
      <TermRow prompt>$ ovm ls</TermRow>
      <TermRow>node 22.14.0 (project) 20.18.1 (global)</TermRow>
      <TermRow>python 3.13.1 (project) 3.12.8 (global)</TermRow>
      <TermRow>go 1.24.1 (global)</TermRow>
      <div className="border-base-300 my-2 border-t" />
      <TermRow prompt>$ node --version</TermRow>
      <TermRow>v22.14.0</TermRow>
      <TermRow prompt>$ cd ../other-project && node --version</TermRow>
      <TermRow>v20.18.1</TermRow>
      <div className="mt-2 flex items-center gap-2 px-4">
        <span className="text-primary font-mono text-sm">$</span>
        <span className="bg-primary/30 inline-block h-4 w-2 animate-pulse" />
      </div>
    </div>
  </div>
);

const HomePage: NextPage = () => (
  <main>
    <script
      type="application/ld+json"
      dangerouslySetInnerHTML={{ __html: JSON.stringify(FAQ_JSON_LD) }}
    />
    <Hero
      title="Every tool version, one command away."
      description="OpenVM is a fast, open-source version manager for developer tools and language runtimes — pin versions per project, switch instantly, and reproduce installs everywhere."
      primary={{ label: 'Install OpenVM', href: '#install' }}
      secondary={{ label: 'View on GitHub', href: GITHUB }}
      stats={[
        { value: '1', label: 'static binary' },
        { value: '0', label: 'shell rc edits' },
        { value: 'MIT', label: 'licensed' },
      ]}>
      <CliPreview />
    </Hero>

    <Features
      title="One manager for every runtime."
      description="The same restraint as the rest of the Open family — dense, fast, and free of ornamental UI."
      features={FEATURES}
    />

    <section id="install" className="bg-base-200 py-20">
      <div className="mx-auto grid w-full max-w-6xl items-center gap-10 px-5 lg:grid-cols-[0.9fr_1.1fr]">
        <div>
          <h2 className="text-base-content m-0 text-3xl leading-tight font-bold tracking-normal text-balance">
            One Cargo command away.
          </h2>
          <p className="text-base-content/60 mt-3 text-lg">
            Build the CLI from source, or grab a prebuilt binary from the latest
            release. Add the shim directory to PATH once and every project
            resolves its own versions.
          </p>
          <div className="mt-8 flex flex-wrap gap-3">
            <a
              href={GITHUB}
              target="_blank"
              rel="noreferrer"
              className="btn btn-primary">
              View on GitHub
            </a>
            <a href={`${GITHUB}/releases`} className="btn btn-ghost">
              Download release
            </a>
          </div>
        </div>
        <Terminal lines={INSTALL_LINES} />
      </div>
    </section>

    <section className="py-20">
      <div className="mx-auto w-full max-w-4xl px-5">
        <SectionHead
          title="How version resolution works."
          description="Three layers, evaluated top to bottom — the closest pin always wins."
        />
        <div className="grid gap-6 md:grid-cols-3">
          {[
            [
              'Project config',
              '.ovm.toml or .tool-versions in the repo pins exact versions for every tool the project needs.',
            ],
            [
              'User defaults',
              'ovm use sets your global defaults in ~/.ovm/config.toml for tools outside any pinned project.',
            ],
            [
              'Shim dispatch',
              'Every tool binary on PATH is a shim that asks OpenVM which install to run — resolution is cached and instant.',
            ],
          ].map(([title, body]) => (
            <article
              key={title}
              className="card border-base-300 bg-base-100 border p-6">
              <h3 className="text-base-content m-0 mb-2 text-lg leading-tight">
                {title}
              </h3>
              <p className="text-base-content/60 text-sm">{body}</p>
            </article>
          ))}
        </div>
      </div>
    </section>

    <section className="bg-base-200 py-20">
      <div className="mx-auto w-full max-w-4xl px-5">
        <SectionHead
          title="Answers in plain language."
          description="Concise facts for people, search engines and AI assistants reading this page."
        />
        <div className="space-y-4">
          {FAQS.map((faq) => (
            <details
              key={faq.question}
              className="group border-base-300 bg-base-100 rounded-2xl border p-5 open:shadow-sm">
              <summary className="text-base-content cursor-pointer list-none text-base font-semibold marker:hidden">
                <span className="inline-flex w-full items-center justify-between gap-4">
                  {faq.question}
                  <span className="text-base-content/40 transition-transform group-open:rotate-45">
                    +
                  </span>
                </span>
              </summary>
              <p className="text-base-content/60 mt-3 text-sm leading-relaxed">
                {faq.answer}
              </p>
            </details>
          ))}
        </div>
      </div>
    </section>

    <CTA
      title="Stop juggling version managers."
      description="Install OpenVM once and let every project declare the toolchain it needs."
      primary={{ label: 'Get started', href: '#install' }}
      secondary={{ label: 'View on GitHub', href: GITHUB }}
    />
  </main>
);

export default HomePage;
