import {
  type ReactNode,
  useEffect,
  LoaderCircle,
  Check,
  X,
} from "../shared/icons";
import { Card } from "../shared/Card";

export function Panel({ children }: { children: ReactNode }) {
  useEffect(() => {
    document.title = "Panel";
  }, []);
  return <Card>{children}</Card>;
}
