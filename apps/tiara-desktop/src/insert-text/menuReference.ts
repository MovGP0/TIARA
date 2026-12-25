// TIARA menu definition. Handler names and addresses are optional navigation metadata.
export interface TextMenuReference
{
  readonly id: string; readonly caption: string; readonly label: string;
  readonly accelerator?: number; readonly shortcut?: string; readonly separator?: boolean;
  readonly handler?: string; readonly address?: string; readonly children?: readonly TextMenuReference[];
}
export const textMenuReference: readonly TextMenuReference[] = [
  {
    "id": "OpenMnu",
    "caption": "&Open...",
    "label": "Open...",
    "accelerator": 0,
    "handler": "OpenMnuClick",
    "address": "0146c2d0"
  },
  {
    "id": "SaveMnu",
    "caption": "&Save...",
    "label": "Save...",
    "accelerator": 0,
    "handler": "SaveMnuClick",
    "address": "0146c460"
  },
  {
    "id": "SaveAsMnu",
    "caption": "Save &As...",
    "label": "Save As...",
    "accelerator": 5,
    "handler": "SaveAsMnuClick",
    "address": "0146c470"
  },
  {
    "id": "N3",
    "caption": "-",
    "label": "-",
    "separator": true
  },
  {
    "id": "CutMnu",
    "caption": "Cut",
    "label": "Cut",
    "shortcut": "Ctrl+X",
    "handler": "CutMnuClick",
    "address": "0146c690"
  },
  {
    "id": "CopyMnu",
    "caption": "Copy",
    "label": "Copy",
    "shortcut": "Ctrl+C",
    "handler": "CopyMnuClick",
    "address": "0146c6b0"
  },
  {
    "id": "PasteMnu",
    "caption": "Paste",
    "label": "Paste",
    "shortcut": "Ctrl+V",
    "handler": "PasteMnuClick",
    "address": "0146c6d0"
  },
  {
    "id": "Selectall1",
    "caption": "Select all",
    "label": "Select all",
    "shortcut": "Ctrl+A",
    "handler": "Selectall1Click",
    "address": "0146ca10"
  },
  {
    "id": "N1",
    "caption": "-",
    "label": "-",
    "separator": true
  },
  {
    "id": "AutoWrapMnu",
    "caption": "Wrap lines",
    "label": "Wrap lines",
    "handler": "AutoWrapMnuClick",
    "address": "0146c620"
  },
  {
    "id": "N2",
    "caption": "-",
    "label": "-",
    "separator": true
  },
  {
    "id": "PopupText",
    "caption": "Popup text",
    "label": "Popup text",
    "handler": "PopupTextClick",
    "address": "0146c6f0"
  },
  {
    "id": "Background1",
    "caption": "&Background",
    "label": "Background",
    "accelerator": 0,
    "children": [
      {
        "id": "TransparentMnu",
        "caption": "Transparent",
        "label": "Transparent",
        "handler": "TransparentMnuClick",
        "address": "0146b9c0"
      },
      {
        "id": "OpaqueMnu",
        "caption": "Opaque...",
        "label": "Opaque...",
        "handler": "OpaqueMnuClick",
        "address": "0146ba00"
      }
    ]
  },
  {
    "id": "Border1",
    "caption": "B&order",
    "label": "Border",
    "accelerator": 1,
    "children": [
      {
        "id": "NoneMnu",
        "caption": "None",
        "label": "None",
        "handler": "NoneMnuClick",
        "address": "0146bdb0"
      },
      {
        "id": "SolidMnu",
        "caption": "Solid",
        "label": "Solid",
        "handler": "SolidMnuClick",
        "address": "0146be00"
      },
      {
        "id": "DottedMnu",
        "caption": "Dotted",
        "label": "Dotted",
        "handler": "DottedMnuClick",
        "address": "0146c1f0"
      }
    ]
  },
  {
    "id": "Properties1",
    "caption": "&Properties...",
    "label": "Properties...",
    "accelerator": 0,
    "handler": "Properties1Click",
    "address": "0146b080"
  }
];
