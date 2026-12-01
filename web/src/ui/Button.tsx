import { cva, type VariantProps } from "class-variance-authority";
import type { ComponentProps } from "react";

const button = cva(
  "inline-flex items-center gap-1.5 text-control-text transition-colors hover:bg-control-hover focus-visible:outline-2 focus-visible:outline-accent disabled:opacity-50",
  {
    variants: {
      variant: {
        icon: "size-8 justify-center rounded border border-control-border bg-control",
        toolbar: "h-8 justify-center rounded border border-control-border bg-control px-3 font-mono text-xs",
        /** One part of a joined control. The group draws the border. */
        segment: "h-full justify-center bg-control px-3 font-mono text-xs",
        /** A row in a menu. */
        item: "h-8 w-full justify-start rounded px-3 font-mono text-xs",
      },
    },
    defaultVariants: { variant: "toolbar" },
  },
);

type ButtonProps = ComponentProps<"button"> & VariantProps<typeof button>;

export function Button({ variant, className, type = "button", ...props }: ButtonProps) {
  return <button type={type} className={button({ variant, className })} aria-label={props.title} {...props} />;
}
