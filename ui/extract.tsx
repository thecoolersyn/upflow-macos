import { FolderOutput, RefreshCw } from "lucide-react";
import { isMac } from "./api";
import { Button } from "./components";

const windowsSteps = [
  "Right-click the ZIP and choose “Extract All…”.",
  "Open the new Upflow folder.",
  "Double-click Upflow.exe in there.",
];

const macSteps = [
  "Open Terminal and run “brew install ffmpeg”.",
  "Or pick an FFmpeg executable in Settings.",
  "upflow finds FFmpeg beside the app, in Homebrew and on your PATH.",
];

export function ExtractScreen({ onCheck }: { onCheck?: () => void }) {
  const steps = isMac ? macSteps : windowsSteps;
  return (
    <main className="extract">
      <div className="extract-card">
        <span className="extract-icon">
          <FolderOutput />
        </span>
        <h1>{isMac ? "FFmpeg is missing" : "Extract upflow first"}</h1>
        <p className="extract-copy">
          {isMac
            ? "upflow needs FFmpeg and FFprobe to convert videos."
            : "Windows only pulled Upflow.exe out of the ZIP, so the tools it needs are still inside."}
        </p>
        <ol className="extract-steps">
          {steps.map((step, index) => (
            <li key={step}>
              <span className="extract-step-number">{index + 1}</span>
              {step}
            </li>
          ))}
        </ol>
        {isMac && onCheck && (
          <Button className="compact" onClick={onCheck}>
            <RefreshCw />
            Check again
          </Button>
        )}
      </div>
    </main>
  );
}
