import { useEffect, useState } from "react";
import { api } from "../bridge";
import Logo from "./Logo";

interface ThumbProps {
  url: string;
  referer?: string;
  alt?: string;
}

export default function Thumb({ url, referer, alt = "" }: ThumbProps) {
  const [src, setSrc] = useState("");

  useEffect(() => {
    let alive = true;
    setSrc("");
    if (!url) return;
    api
      .fetchThumb(url, referer || null)
      .then((data) => {
        if (alive) setSrc(data);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [url, referer]);

  if (!src) {
    return (
      <div className="thumb-placeholder" aria-hidden="true">
        <Logo size={36} />
      </div>
    );
  }
  return <img className="thumb-image" src={src} alt={alt} />;
}
