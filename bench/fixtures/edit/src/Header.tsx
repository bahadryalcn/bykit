import { useState } from "react";
import { Button } from "../shared/Button";

export function Header({ title }: { title: string }) {
  const [open, setOpen] = useState(false);
  return (
    <header className="header">
      <h1>{title}</h1>
      <Button onClick={() => setOpen(!open)}>Menu</Button>
      {open ? <nav className="nav">links</nav> : null}
    </header>
  );
}
