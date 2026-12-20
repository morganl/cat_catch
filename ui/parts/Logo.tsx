interface LogoProps {
  size?: number;
}

export default function Logo({ size = 28 }: LogoProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 48 48" aria-hidden="true">
      <path
        fill="currentColor"
        d="M9.5 8.5 20.2 15.4A14.6 14.6 0 0 1 24 14.8c1.3 0 2.6.2 3.8.6L38.5 8.5c1-.5 2.2.3 2 1.5l-1.8 9.9c.9 1.9 1.4 4 1.4 6.2 0 8.4-7.5 14.7-16.1 14.7S7.9 34.5 7.9 26.1c0-2.2.5-4.3 1.4-6.2L7.5 10c-.2-1.2 1-2 2-1.5Z"
      />
      <circle cx="18.4" cy="26.2" r="2.3" fill="var(--logo-face, #fff)" />
      <circle cx="29.6" cy="26.2" r="2.3" fill="var(--logo-face, #fff)" />
      <path
        fill="var(--logo-face, #fff)"
        d="M24 30.2c1.2 0 2.2.7 2.2 1.6 0 1.5-1.3 2.7-2.2 3.4-.9-.7-2.2-1.9-2.2-3.4 0-.9 1-1.6 2.2-1.6Z"
      />
    </svg>
  );
}
