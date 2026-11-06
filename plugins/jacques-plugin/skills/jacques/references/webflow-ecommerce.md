# Webflow Ecommerce

Load only for commerce work. Baseline checked 2026-11-05. Use dedicated Ecommerce
API operations; generic CMS write support is not a commerce integration contract.

Contents: [Catalog design](#platform-fit-and-catalog-design),
[Implementation](#catalog-implementation),
[Inventory/fulfillment](#inventory-and-external-fulfillment),
[Orders/refunds](#orders-and-refunds),
[Imports/retired features](#imports-and-retired-features).

## Platform fit and catalog design

For a new shop, establish requirements that affect the architecture: catalog and
variant size, currency, localization, payments, shipping, digital delivery and
fulfillment ownership. Do not repeat this discovery for an isolated catalog edit.

- Enabling Ecommerce is permanent: system Collections and reserved routes cannot
  simply be removed. Native Ecommerce products/categories/pages cannot be localized
  with Localize. Do not promise multilingual commerce from CMS localization alone.
- Products, SKUs and categories all count toward Ecommerce capacity. Every product
  has at least a default SKU, counted separately. Forty products with 12 SKUs each
  and five categories consume 525 items. Check the actual plan when sizing a shop.
- The current limit is three option sets and 50 variants/product. Deleting an
  option set removes its associated variants; it is not harmless cleanup.
- Keep parent content/categories/options on the product and variant-specific
  price, imagery, stock and merchant SKU on the SKU. Distinguish Webflow product
  IDs, SKU item IDs, SKU Collection IDs, option/value IDs and merchant SKU text.
- For external catalogs or print-on-demand, designate the owner of product copy,
  prices, available stock, orders and fulfillment. Persist external product and
  variant mappings; do not identify variants only by mutable labels or slugs.
- Configure payment/shipping/tax/checkout settings through supported interfaces.
  The settings API is not a general configuration-write API. Changing store currency
  does not convert existing prices and drafts products: treat it as a migration.

## Catalog implementation

Create Product & SKU makes one default SKU from the first value of each option
set. Unlike the Designer's option UI, that API does not create all combinations.
Read returned IDs, create missing variants explicitly and select the default SKU
deliberately; it supplies default storefront price/imagery before selection.

Product/SKU writes have publishStatus staging or live, default staging, and set
the product type to Advanced. Set shipping/download-related fields intentionally
instead of relying on that type label. Preserve the intended publication state.

Use the request schema rather than copying response-shaped curl examples. Product
updates use a product wrapper; SKU option mappings belong inside
sku.fieldData["sku-values"]. Serialize money with explicit currency-aware rules;
do not assume every currency uses two decimal places. A representative known-price
round trip is useful before a bulk repricing, not a reason to exercise checkout
after every copy edit.

Keep native cart/checkout behavior intact while styling. Make variant selection,
out-of-stock and unavailable combinations, quantity feedback, errors, empty cart
and confirmation states clear where the requested work touches them. Price,
imagery and stock should describe the selected SKU. Preserve mobile/keyboard use.
Ecommerce values bound into custom code embeds do not automatically react to
variant selection; choose an explicit supported update path when displaying them.

## Inventory and external fulfillment

Inventory routes use the SKU Collection ID and SKU item ID. quantity is an
absolute replacement; updateQuantity is a signed delta. A retried delta can apply
twice; a stale absolute value can overwrite a newer sale. Webflow already reduces
tracked stock after payment collection: do not decrement it again on an order event.

For synchronization, coordinate writers and reconcile uncertain outcomes. An
inventory webhook reports available quantity, not a delta to blindly replay.
Use an operation record or external idempotency support when consequential work
can be retried; do not invent an Idempotency-Key contract for Webflow commerce.

Keep shipment creation, tracking update, Webflow fulfillment, customer messages,
refunds and stock restoration distinct. For a fulfillment integration, reconcile
the provider shipment before marking Webflow fulfilled. A fulfilled status is not
proof that a warehouse accepted or dispatched a shipment.

## Orders and refunds

| API operation | Boundary |
| --- | --- |
| PATCH order | comment, shippingProvider, shippingTracking and shippingTrackingURL; not arbitrary line-item/address/total editing |
| POST /v2/sites/{site_id}/orders/{order_id}/fulfill | sendOrderFulfilledEmail defaults false; choose notification intent explicitly |
| POST /v2/sites/{site_id}/orders/{order_id}/refund | Documented Stripe charge reversal and refunded status; only optional reason is exposed |

Do not promise partial-refund amounts, PayPal parity, automatic restocking or
notification suppression from the refund endpoint. Preserve opaque returned
order IDs. After a lost response, inspect order/provider state before repeating
a shipment or financial operation. These actions must fit the user's task authority.

No inspected catalog endpoint promises a transaction spanning product creation,
SKU writes, stock and publication. On interrupted bulk work, reconcile existing
products and option combinations, then apply only missing changes. Do not delete
and recreate a partially synchronized catalog as a default recovery strategy.

## Imports and retired features

Ecommerce CSV skips incoming products whose handles already exist; it is not an
upsert. Custom-field mapping is unsupported, and an invalid variant row can skip
the whole product and its variants. Review relevant import errors and preserve
asset ownership; exports reference source-site URLs. Use explicit API ID mappings
for recurring sync. Regular CMS CSV has different update behavior.

Native User Accounts were sunset on 2026-01-29 and Logic on 2025-06-27. Do not
design new membership or automation work around old tutorials. Existing Stripe
subscriptions can continue charging after access features disappear; billing and
access are separate migration concerns.

Sources:
- [Ecommerce overview](https://help.webflow.com/hc/en-us/articles/33961345384339-Webflow-Ecommerce-overview)
- [Store setup and currency](https://help.webflow.com/hc/en-us/articles/33961398627219-Set-up-your-Webflow-Ecommerce-store)
- [Catalog capacity](https://help.webflow.com/hc/en-us/articles/33961432087955-Add-and-manage-products-and-categories)
- [Options and variants](https://help.webflow.com/hc/en-us/articles/33961334531347-Create-product-options-and-variants)
- [Create product](https://developers.webflow.com/data/reference/ecommerce/products/create)
- [Update product](https://developers.webflow.com/data/reference/ecommerce/products/update)
- [Update SKU](https://developers.webflow.com/data/reference/ecommerce/products/update-sku)
- [Inventory API](https://developers.webflow.com/data/reference/ecommerce/inventory/update)
- [Inventory behavior](https://help.webflow.com/hc/en-us/articles/33961328022163-Track-and-manage-your-store-inventory)
- [Order updates](https://developers.webflow.com/data/reference/ecommerce/orders/update)
- [Fulfill](https://developers.webflow.com/data/reference/ecommerce/orders/update-fulfill)
- [Refund](https://developers.webflow.com/data/reference/ecommerce/orders/refund)
- [Ecommerce CSV](https://help.webflow.com/hc/en-us/articles/33961361857811-Import-export-Ecommerce-products-and-variants)
- [Dynamic embeds](https://help.webflow.com/hc/en-us/articles/33961390851731-Use-dynamic-data-in-custom-code-embeds)
- [User Accounts sunset](https://help.webflow.com/hc/en-us/articles/36046006227731-User-Accounts-sunset)
- [Logic sunset](https://help.webflow.com/hc/en-us/articles/36045959707667-Logic-sunset)
