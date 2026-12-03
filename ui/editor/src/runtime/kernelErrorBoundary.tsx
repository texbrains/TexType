// The window when its interface could not start: the reason, the stack and a reload button, in the editor's look
// (kernelErrorBoundary.module.css).
import { Component, type ErrorInfo, type ReactNode } from "react";
import { Button } from "../controls/Button";
import { errorMessage } from "./errorMessage";
import styles from "./kernelErrorBoundary.module.css";

interface Props {
  children: ReactNode;
  title?: ReactNode;
  description?: ReactNode;
  reloadLabel?: ReactNode;
  logContext?: string;
}

interface State {
  error: unknown | null;
}

export class KernelErrorBoundary extends Component<Props, State> {
  state: State = { error: null };

  static getDerivedStateFromError(error: unknown): State {
    return { error };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    console.error(
      this.props.logContext ?? "TexType editor crashed",
      error,
      info,
    );
  }

  render() {
    const error = this.state.error;
    if (!error) return this.props.children;

    return (
      <main role="alert" className={styles.page}>
        <strong className={styles.title}>{this.props.title ?? "TexType 界面加载失败"}</strong>
        <p className={styles.description}>{this.props.description ?? "界面加载失败。"}</p>
        <pre className={styles.stack}>
          {error instanceof Error && error.stack
            ? error.stack
            : errorMessage(error, "Unknown TexType interface error")}
        </pre>
        <div>
          <Button kind="primary" onClick={() => window.location.reload()}>
            {this.props.reloadLabel ?? "重新加载"}
          </Button>
        </div>
      </main>
    );
  }
}
