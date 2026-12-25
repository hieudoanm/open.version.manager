import Link from 'next/link';

const NotFound = () => (
  <main className="grid min-h-screen place-items-center px-6">
    <div className="card border-base-300 bg-base-100 max-w-md rounded-3xl border p-8 text-center shadow-sm">
      <p className="text-base-content/50 font-mono text-sm">404</p>
      <h1 className="text-base-content mt-3 text-3xl font-semibold tracking-tight">
        Signal not found
      </h1>
      <p className="text-base-content/60 mt-3">
        The page you requested does not exist.
      </p>
      <Link href="/" className="btn btn-primary mt-6">
        Return home
      </Link>
    </div>
  </main>
);

export default NotFound;
