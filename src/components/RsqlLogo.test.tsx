import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { axe } from "vitest-axe";
import { RsqlLogo } from "./RsqlLogo";

describe("RsqlLogo", () => {
  it("renders symbol variant as a decorative image without wordmark text", async () => {
    const { container } = render(<RsqlLogo variant="symbol" size="sm" />);
    const img = container.querySelector("img");

    expect(img).not.toBeNull();
    expect(img).toHaveAttribute("aria-hidden", "true");
    expect(img).toHaveAttribute("alt", "");
    expect(img).toHaveClass("size-5");
    expect(screen.queryByText("rSQL")).not.toBeInTheDocument();
    expect(await axe(container)).toHaveNoViolations();
  });

  it("renders horizontal variant with symbol, wordmark, and tagline", async () => {
    const { container } = render(<RsqlLogo variant="horizontal" size="md" />);

    expect(container.querySelector("img")).toHaveAttribute(
      "aria-hidden",
      "true"
    );
    expect(screen.getByText("rSQL")).toBeInTheDocument();
    expect(screen.getByText("MODERN SQL IDE")).toBeInTheDocument();
    expect(await axe(container)).toHaveNoViolations();
  });

  it("renders stacked variant with symbol, wordmark, and tagline", async () => {
    const { container } = render(<RsqlLogo variant="stacked" size="lg" />);
    const img = container.querySelector("img");

    expect(img).toHaveAttribute("aria-hidden", "true");
    expect(img).toHaveClass("size-16");
    expect(screen.getByText("rSQL")).toBeInTheDocument();
    expect(screen.getByText("MODERN SQL IDE")).toBeInTheDocument();
    expect(await axe(container)).toHaveNoViolations();
  });

  it("renders wordmark variant without image and respects showTagline=false", async () => {
    const { container } = render(
      <RsqlLogo variant="wordmark" showTagline={false} />
    );

    expect(container.querySelector("img")).toBeNull();
    expect(screen.getByText("rSQL")).toBeInTheDocument();
    expect(screen.queryByText("MODERN SQL IDE")).not.toBeInTheDocument();
    expect(await axe(container)).toHaveNoViolations();
  });
});
