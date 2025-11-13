use anchor_lang::prelude::*;
use anchor_spl::associated_token::AssociatedToken;
use anchor_spl::token::{self, Mint, Token, TokenAccount, Transfer};

declare_id!("7xKsee5s3xsXA49X7C5xF3nb8NKP3gXgPiqYxoYfyLkZ");

#[program]
pub mod going_protocol {
    use super::*;

    // Instruction for the Marketplace Flow
    pub fn create_marketplace_shipment(
        ctx: Context<CreateMarketplaceShipment>,
        amount: u64,
    ) -> Result<()> {
        // Initialize the Shipment account state
        let shipment = &mut ctx.accounts.shipment;
        shipment.creator = ctx.accounts.buyer_signer.key();
        shipment.buyer = ctx.accounts.buyer_signer.key();
        shipment.seller = ctx.accounts.seller.key();
        shipment.escrow_amount = amount;
        shipment.escrow_type = EscrowType::Marketplace;
        shipment.status = ShipmentStatus::Pending; // Set initial status, seller must confirm later
        shipment.created_at = Clock::get()?.unix_timestamp;
        shipment.delivered_at = 0;

        // Transfer funds from buyer to the escrow vault
        let cpi_accounts = Transfer {
            from: ctx.accounts.buyer_token_account.to_account_info(),
            to: ctx.accounts.escrow_vault.to_account_info(),
            authority: ctx.accounts.buyer_signer.to_account_info(),
        };
        let cpi_program = ctx.accounts.token_program.to_account_info();
        let cpi_ctx = CpiContext::new(cpi_program, cpi_accounts);
        token::transfer(cpi_ctx, amount)?;

        Ok(())
    }

    // Instruction for the Logistics-Only Flow
    pub fn create_logistics_shipment(
        ctx: Context<CreateLogisticsShipment>,
        amount: u64,
        buyer: Pubkey,
        seller: Pubkey
    ) -> Result<()> {
        let shipment = &mut ctx.accounts.shipment;
        shipment.creator = ctx.accounts.company_signer.key();
        shipment.buyer = buyer;
        shipment.seller = seller;
        shipment.escrow_amount = amount;
        shipment.escrow_type = EscrowType::LogisticsOnly;
        shipment.status = ShipmentStatus::Pending;
        shipment.created_at = Clock::get()?.unix_timestamp;
        shipment.delivered_at = 0;

        // Logic to transfer from company vault to escrow will be added in a future step.

        Ok(())
    }
}

// Using a constant for the space calculation for clarity and reusability.
const SHIPMENT_ACCOUNT_SPACE: usize = 8 + (4 * 32) + 8 + 1 + 1 + (2 * 8) + 32;

#[account]
pub struct Shipment {
    pub creator: Pubkey,
    pub buyer: Pubkey,
    pub seller: Pubkey,
    pub current_driver: Pubkey,
    pub escrow_amount: u64,
    pub escrow_type: EscrowType,
    pub status: ShipmentStatus,
    pub created_at: i64,
    pub delivered_at: i64,
}

#[derive(Accounts)]
pub struct CreateMarketplaceShipment<'info> {
    #[account(
        init,
        payer = buyer_signer,
        space = SHIPMENT_ACCOUNT_SPACE,
        seeds = [b"shipment", buyer_signer.key().as_ref(), seller.key().as_ref()],
        bump
    )]
    pub shipment: Account<'info, Shipment>,

    #[account(
        init,
        payer = buyer_signer,
        token::mint = mint,
        token::authority = shipment, // The shipment account PDA is the authority of the vault
        seeds = [b"vault", shipment.key().as_ref()],
        bump
    )]
    pub escrow_vault: Account<'info, TokenAccount>,

    #[account(mut)]
    pub buyer_signer: Signer<'info>,
    #[account(mut)]
    pub buyer_token_account: Account<'info, TokenAccount>,

    /// CHECK: The seller account is only used to store its public key and is not written to.
    pub seller: AccountInfo<'info>,

    pub mint: Account<'info, Mint>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
    pub rent: Sysvar<'info, Rent>,
}

#[derive(Accounts)]
pub struct CreateLogisticsShipment<'info> {
    #[account(
        init,
        payer = company_signer,
        space = SHIPMENT_ACCOUNT_SPACE,
        seeds = [b"shipment", company_signer.key().as_ref(), buyer.key().as_ref()],
        bump
    )]
    pub shipment: Account<'info, Shipment>,

    #[account(mut)]
    pub company_signer: Signer<'info>,

    /// CHECK: The buyer account is only used for data storage in this instruction.
    pub buyer: AccountInfo<'info>,
    
    pub system_program: Program<'info, System>,
}


#[derive(AnchorSerialize, AnchorDeserialize, Clone, PartialEq, Eq)]
pub enum ShipmentStatus {
    Pending,              // Escrow funded, waiting for seller to prepare package
    ReadyForPickup,       // Seller has marked it as ready
    InTransitToVirtualHub, // Driver A has picked it up
    PendingRelay,         // Driver A is at the hub
    InTransitToDestination, // Driver B has picked it up from Driver A
    Delivered,            // Driver B has delivered to buyer, 24h window starts
    Dispute,              // Buyer opened a dispute
    Completed,            // Escrow released successfully
    Cancelled,            // Shipment cancelled
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, PartialEq, Eq)]
pub enum EscrowType {
    Marketplace,    // Escrow holds Product Cost + Shipping Fee
    LogisticsOnly,  // Escrow holds Shipping Fee only
}

