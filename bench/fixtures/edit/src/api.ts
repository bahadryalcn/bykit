import type { User } from "./types";

export async function fetchUser(id: string): Promise<User> {
  const res = await fetch(`/api/users/${id}`);
  if (!res.ok) throw new Error("request failed");
  return (await res.json()) as User;
}
